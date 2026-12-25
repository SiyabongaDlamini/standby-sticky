use crate::icons::sticky_note_silhouette;
use crate::lists::{
    auto_convert_checkbox_edit, checked_item_text_ranges_utf16, smart_enter_edit,
    toggle_checkbox_at_click, toggle_checklist_on_selection,
};
use crate::render::{note_layout, render_sticky};
use crate::state::{Action, AppState, HandwritingStyle, PaperColor, SizePreset, SoundCue, ViewMode};
use crate::theme::{PaperTheme, Rgba, handwriting_font};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameVibrantDark, NSApplication,
    NSApplicationActivationPolicy, NSAutoresizingMaskOptions, NSBackgroundColorAttributeName,
    NSBezierPath, NSBitmapImageRep, NSBorderType, NSColor, NSEvent, NSEventModifierFlags, NSFont,
    NSFontAttributeName, NSForegroundColorAttributeName, NSGraphicsContext,
    NSHapticFeedbackManager, NSHapticFeedbackPattern, NSHapticFeedbackPerformanceTime,
    NSHapticFeedbackPerformer, NSImage, NSMenu, NSMenuItem, NSMutableParagraphStyle, NSPanel,
    NSParagraphStyleAttributeName, NSPasteboard, NSPasteboardTypeString, NSScreen, NSScrollView,
    NSScrollerStyle, NSSound, NSStatusBar, NSStatusItem, NSStrikethroughStyleAttributeName,
    NSTextView, NSTrackingArea,
    NSTrackingAreaOptions, NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
    NSVisualEffectState, NSVisualEffectView, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{
    NSDefaultRunLoopMode, NSDictionary, NSNumber, NSObject, NSObjectProtocol, NSRange, NSRunLoop,
    NSRunLoopCommonModes, NSString, NSTimer,
};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

// macOS NSStatusWindowLevel = 25 (floats above normal apps, palettes, and full-screen Spaces)
const STANDBY_WINDOW_LEVEL: isize = 25;

#[derive(Default)]
struct DragState {
    dragging: bool,
    start_mouse: CGPoint,
    start_origin: CGPoint,
    scroll_accum_x: f64,
    scroll_accum_y: f64,
}

type HotkeyQueue = Arc<Mutex<VecDeque<Action>>>;
type SharedState = Rc<RefCell<AppState>>;

// ============================================================================
// ALWAYS-ON-TOP FLOATING NSPanel (Identical window flags to StandBy Kanban)
// ============================================================================

pub struct StandByPanelIvars;

define_class!(
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "StandByStickyPanel"]
    #[ivars = StandByPanelIvars]
    pub struct StandByPanel;

    impl StandByPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            false
        }
    }
);

impl StandByPanel {
    pub fn new(mtm: MainThreadMarker, frame: CGRect) -> Retained<Self> {
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let this = mtm.alloc::<Self>().set_ivars(StandByPanelIvars);
        let panel: Retained<Self> = unsafe {
            msg_send![
                super(this),
                initWithContentRect: frame,
                styleMask: style,
                backing: objc2_app_kit::NSBackingStoreType::Buffered,
                defer: false
            ]
        };

        panel.setLevel(STANDBY_WINDOW_LEVEL);
        panel.setFloatingPanel(true);
        panel.setHidesOnDeactivate(false);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(true);
        panel.setMovableByWindowBackground(false);
        panel.setIgnoresMouseEvents(false);
        panel.setAcceptsMouseMovedEvents(true);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary,
        );

        panel
    }
}

// ============================================================================
// EMBEDDED NATIVE NSTextView (Multi-line Handwriting, Copy, Paste, Text Sizing)
// ============================================================================

pub struct StickyTextViewIvars {
    state: SharedState,
    action_queue: HotkeyQueue,
}

define_class!(
    #[unsafe(super(NSTextView))]
    #[thread_kind = MainThreadOnly]
    #[name = "StandByStickyTextView"]
    #[ivars = StickyTextViewIvars]
    pub struct StickyTextView;

    impl StickyTextView {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let mtm = MainThreadMarker::from(self);
            let app = NSApplication::sharedApplication(mtm);
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);
            if let Some(win) = self.window() {
                win.makeKeyAndOrderFront(None);
                win.makeFirstResponder(Some(self));
            }
            {
                let mut st = self.ivars().state.borrow_mut();
                st.editing = true;
            }

            // Clicking directly on a ☐ or ☑ checkbox toggles it immediately!
            let local_pt = self.convertPoint_fromView(event.locationInWindow(), None);
            let char_idx = self.characterIndexForInsertionAtPoint(local_pt);
            let current_text = self.string().to_string();
            if let Some((rep_start, rep_len, flipped)) = toggle_checkbox_at_click(&current_text, char_idx) {
                let ns_rep = NSString::from_str(&flipped);
                let range = NSRange::new(rep_start, rep_len);
                unsafe {
                    let _: () = msg_send![self, insertText: &*ns_rep, replacementRange: range];
                }
                self.restyle_checked_lines();
                let updated = self.string().to_string();
                self.ivars().state.borrow_mut().update_active_note_text(&updated);
                let performer = NSHapticFeedbackManager::defaultPerformer();
                performer.performFeedbackPattern_performanceTime(
                    NSHapticFeedbackPattern::Generic,
                    NSHapticFeedbackPerformanceTime::Now,
                );
                if self.ivars().state.borrow().config.sound_enabled {
                    if let Some(sound) = NSSound::soundNamed(&NSString::from_str("Pop")) {
                        sound.setLoops(false);
                        sound.stop();
                        sound.setVolume(0.28);
                        sound.play();
                    }
                }
                self.notify_parent_redraw();
                return;
            }

            self.notify_parent_redraw();
            unsafe {
                let _: () = msg_send![super(self), mouseDown: event];
            }
        }

        #[unsafe(method(becomeFirstResponder))]
        fn become_first_responder(&self) -> bool {
            let ok: bool = unsafe { msg_send![super(self), becomeFirstResponder] };
            if ok {
                self.ivars().state.borrow_mut().editing = true;
                self.notify_parent_redraw();
            }
            ok
        }

        #[unsafe(method(resignFirstResponder))]
        fn resign_first_responder(&self) -> bool {
            let ok: bool = unsafe { msg_send![super(self), resignFirstResponder] };
            if ok {
                self.ivars().state.borrow_mut().editing = false;
                self.notify_parent_redraw();
            }
            ok
        }

        #[unsafe(method(didChangeText))]
        fn did_change_text(&self) {
            unsafe {
                let _: () = msg_send![super(self), didChangeText];
            }
            let current = self.string().to_string();
            let sel_range = self.selectedRange();
            if sel_range.length == 0 {
                if let Some((rep_start, rep_len, rep_str)) =
                    auto_convert_checkbox_edit(&current, sel_range.location)
                {
                    let ns_rep = NSString::from_str(&rep_str);
                    let range = NSRange::new(rep_start, rep_len);
                    unsafe {
                        let _: () = msg_send![self, insertText: &*ns_rep, replacementRange: range];
                    }
                    return;
                }
            }
            self.restyle_checked_lines();
            let txt = self.string().to_string();
            self.ivars().state.borrow_mut().update_active_note_text(&txt);
            self.notify_parent_redraw();
        }

        /// Smart Enter: automatically continues numbered lists (1. -> 2. -> 3.), dash/bullet lists,
        /// and checkbox lists (☐ -> ☐), or cleanly exits the list on an empty list line.
        #[unsafe(method(insertNewline:))]
        fn insert_newline(&self, sender: Option<&AnyObject>) {
            let current = self.string().to_string();
            let sel = self.selectedRange();
            if let Some((rep_start, rep_len, rep_str)) =
                smart_enter_edit(&current, sel.location, sel.length)
            {
                let ns_rep = NSString::from_str(&rep_str);
                let range = NSRange::new(rep_start, rep_len);
                unsafe {
                    let _: () = msg_send![self, insertText: &*ns_rep, replacementRange: range];
                }
                self.restyle_checked_lines();
                let updated = self.string().to_string();
                self.ivars().state.borrow_mut().update_active_note_text(&updated);
                self.notify_parent_redraw();
                return;
            }
            unsafe {
                let _: () = msg_send![super(self), insertNewline: sender];
            }
        }

        /// Always paste as plain text so pasted content adopts the active handwriting style & size cleanly.
        #[unsafe(method(paste:))]
        fn paste_plain(&self, sender: Option<&AnyObject>) {
            unsafe {
                let _: () = msg_send![self, pasteAsPlainText: sender];
            }
        }

        /// Escape exits text editing back to the floating paper view (pressing Esc again hides to Menu Bar).
        #[unsafe(method(cancelOperation:))]
        fn cancel_operation(&self, _sender: Option<&AnyObject>) {
            self.ivars().state.borrow_mut().editing = false;
            if let Some(win) = self.window() {
                if let Some(parent) = self.enclosingScrollView().and_then(|sv| unsafe { sv.superview() }) {
                    win.makeFirstResponder(Some(&parent));
                    parent.setNeedsDisplay(true);
                }
            }
        }

        /// Explicit Command-key handling guarantees ⌘C / ⌘V / ⌘X / ⌘A / ⌘Z / ⌘+ / ⌘- / ⌘0 work in LSUIElement mode.
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> Bool {
            let mods = event.modifierFlags();
            let relevant = mods.intersection(
                NSEventModifierFlags::Command
                    | NSEventModifierFlags::Shift
                    | NSEventModifierFlags::Option
                    | NSEventModifierFlags::Control,
            );

            let key = event
                .charactersIgnoringModifiers()
                .map(|s| s.to_string().to_lowercase())
                .unwrap_or_default();

            if relevant == NSEventModifierFlags::Command {
                match key.as_str() {
                    "c" => {
                        unsafe {
                            let _: () = msg_send![self, copy: Option::<&AnyObject>::None];
                        }
                        return Bool::YES;
                    }
                    "v" => {
                        unsafe {
                            let _: () = msg_send![self, pasteAsPlainText: Option::<&AnyObject>::None];
                        }
                        return Bool::YES;
                    }
                    "x" => {
                        unsafe {
                            let _: () = msg_send![self, cut: Option::<&AnyObject>::None];
                        }
                        return Bool::YES;
                    }
                    "a" => {
                        unsafe {
                            let _: () = msg_send![self, selectAll: Option::<&AnyObject>::None];
                        }
                        return Bool::YES;
                    }
                    "z" => {
                        if let Some(um) = self.undoManager() {
                            if um.canUndo() {
                                um.undo();
                            }
                        }
                        return Bool::YES;
                    }
                    "=" | "+" => {
                        self.enqueue_action(Action::IncreaseFontSize);
                        return Bool::YES;
                    }
                    "-" => {
                        self.enqueue_action(Action::DecreaseFontSize);
                        return Bool::YES;
                    }
                    "0" => {
                        self.enqueue_action(Action::ResetFontSize);
                        return Bool::YES;
                    }
                    "l" => {
                        self.enqueue_action(Action::ToggleChecklist);
                        return Bool::YES;
                    }
                    _ => {}
                }
            } else if relevant == (NSEventModifierFlags::Command | NSEventModifierFlags::Shift) {
                match key.as_str() {
                    "z" => {
                        if let Some(um) = self.undoManager() {
                            if um.canRedo() {
                                um.redo();
                            }
                        }
                        return Bool::YES;
                    }
                    "+" | "=" => {
                        self.enqueue_action(Action::IncreaseFontSize);
                        return Bool::YES;
                    }
                    _ => {}
                }
            }

            unsafe { msg_send![super(self), performKeyEquivalent: event] }
        }
    }
);

impl StickyTextView {
    pub fn new(
        mtm: MainThreadMarker,
        frame: CGRect,
        state: SharedState,
        action_queue: HotkeyQueue,
    ) -> Retained<Self> {
        let this = mtm
            .alloc::<Self>()
            .set_ivars(StickyTextViewIvars { state, action_queue });
        let tv: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };

        tv.setDrawsBackground(false);
        tv.setRichText(false);
        tv.setImportsGraphics(false);
        tv.setEditable(true);
        tv.setSelectable(true);
        tv.setAllowsUndo(true);
        tv.setUsesFindBar(false);
        tv.setAutomaticQuoteSubstitutionEnabled(false);
        tv.setAutomaticDashSubstitutionEnabled(false);
        tv.setVerticallyResizable(true);
        tv.setHorizontallyResizable(false);
        tv.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        tv.setTextContainerInset(CGSize::new(0.0, 0.0));
        tv.setMinSize(frame.size);
        tv.setMaxSize(CGSize::new(10_000.0, 10_000_000.0));

        unsafe {
            let container: Option<Retained<objc2_app_kit::NSTextContainer>> =
                msg_send![&*tv, textContainer];
            if let Some(tc) = container {
                tc.setWidthTracksTextView(true);
                tc.setLineFragmentPadding(4.0);
                tc.setContainerSize(CGSize::new(frame.size.width, 10_000_000.0));
            }
        }

        tv
    }

    fn enqueue_action(&self, action: Action) {
        if let Ok(mut q) = self.ivars().action_queue.lock() {
            q.push_back(action);
        }
    }

    fn notify_parent_redraw(&self) {
        if let Some(parent) = self
            .enclosingScrollView()
            .and_then(|sv| unsafe { sv.superview() })
        {
            parent.setNeedsDisplay(true);
        }
    }

    pub fn apply_paper_style(
        &self,
        theme: &PaperTheme,
        style: HandwritingStyle,
        font_size: f64,
        line_height: f64,
    ) {
        let font = handwriting_font(style, font_size);
        let ink = theme.ink_primary.to_ns_color();
        let caret = if theme.night_mode {
            theme.accent.to_ns_color()
        } else {
            theme.ink_primary.to_ns_color()
        };

        let para = NSMutableParagraphStyle::new();
        para.setMinimumLineHeight(line_height);
        para.setMaximumLineHeight(line_height);

        self.setFont(Some(&font));
        self.setTextColor(Some(&ink));
        self.setInsertionPointColor(Some(&caret));
        self.setDefaultParagraphStyle(Some(&para));

        unsafe {
            let font_obj: &AnyObject = &*(&*font as *const NSFont as *const AnyObject);
            let ink_obj: &AnyObject = &*(&*ink as *const NSColor as *const AnyObject);
            let para_obj: &AnyObject =
                &*(&*para as *const NSMutableParagraphStyle as *const AnyObject);

            let typing_keys: [&NSString; 3] = [
                NSFontAttributeName,
                NSForegroundColorAttributeName,
                NSParagraphStyleAttributeName,
            ];
            let typing_vals: [&AnyObject; 3] = [font_obj, ink_obj, para_obj];
            let typing_attrs: Retained<NSDictionary<NSString, AnyObject>> =
                NSDictionary::from_slices(&typing_keys, &typing_vals);
            let _: () = msg_send![self, setTypingAttributes: &*typing_attrs];

            let sel_bg = theme.selection_bg.to_ns_color();
            let sel_bg_obj: &AnyObject = &*(&*sel_bg as *const NSColor as *const AnyObject);
            let sel_keys: [&NSString; 2] =
                [NSBackgroundColorAttributeName, NSForegroundColorAttributeName];
            let sel_vals: [&AnyObject; 2] = [sel_bg_obj, ink_obj];
            let sel_attrs: Retained<NSDictionary<NSString, AnyObject>> =
                NSDictionary::from_slices(&sel_keys, &sel_vals);
            let _: () = msg_send![self, setSelectedTextAttributes: &*sel_attrs];

            // Re-style existing text storage so handwriting / size / color changes apply immediately
            let storage: Option<Retained<objc2_app_kit::NSTextStorage>> =
                msg_send![self, textStorage];
            if let Some(ts) = storage {
                let len: usize = msg_send![&*ts, length];
                if len > 0 {
                    let range = NSRange::new(0, len);
                    let _: () = msg_send![&*ts, setAttributes: &*typing_attrs, range: range];
                }
            }
        }
        self.restyle_checked_lines();
    }

    /// Styles completed `☑ ` list items with subtle strikethrough + muted ink while keeping
    /// unchecked `☐ ` items crisp.
    pub fn restyle_checked_lines(&self) {
        let (night, color, opacity) = {
            let st = self.ivars().state.borrow();
            (st.config.night_mode, st.active_paper_color(), st.config.opacity)
        };
        let theme = PaperTheme::resolve(night, color, opacity);
        let full_ink = theme.ink_primary.to_ns_color();
        let done_ink = theme.ink_secondary.with_alpha(0.58).to_ns_color();
        let no_strike = NSNumber::new_isize(0);
        let single_strike = NSNumber::new_isize(1);

        let text = self.string().to_string();
        let checked_ranges = checked_item_text_ranges_utf16(&text);

        unsafe {
            let storage: Option<Retained<objc2_app_kit::NSTextStorage>> =
                msg_send![self, textStorage];
            if let Some(ts) = storage {
                let len: usize = msg_send![&*ts, length];
                if len == 0 {
                    return;
                }
                let full_range = NSRange::new(0, len);
                let full_ink_obj: &AnyObject = &*(&*full_ink as *const NSColor as *const AnyObject);
                let no_strike_obj: &AnyObject =
                    &*(&*no_strike as *const NSNumber as *const AnyObject);
                let _: () = msg_send![
                    &*ts,
                    addAttribute: NSForegroundColorAttributeName,
                    value: full_ink_obj,
                    range: full_range
                ];
                let _: () = msg_send![
                    &*ts,
                    addAttribute: NSStrikethroughStyleAttributeName,
                    value: no_strike_obj,
                    range: full_range
                ];

                let done_ink_obj: &AnyObject = &*(&*done_ink as *const NSColor as *const AnyObject);
                let strike_obj: &AnyObject =
                    &*(&*single_strike as *const NSNumber as *const AnyObject);
                for (start, rlen) in checked_ranges {
                    if start + rlen <= len {
                        let r = NSRange::new(start, rlen);
                        let _: () = msg_send![
                            &*ts,
                            addAttribute: NSForegroundColorAttributeName,
                            value: done_ink_obj,
                            range: r
                        ];
                        let _: () = msg_send![
                            &*ts,
                            addAttribute: NSStrikethroughStyleAttributeName,
                            value: strike_obj,
                            range: r
                        ];
                    }
                }
            }
        }
    }

    pub fn toggle_checklist_current_lines(&self) {
        let text = self.string().to_string();
        let sel = self.selectedRange();
        let (rep_start, rep_len, rep_str, new_cursor) =
            toggle_checklist_on_selection(&text, sel.location, sel.length);
        let ns_rep = NSString::from_str(&rep_str);
        let range = NSRange::new(rep_start, rep_len);
        unsafe {
            let _: () = msg_send![self, insertText: &*ns_rep, replacementRange: range];
        }
        self.setSelectedRange(NSRange::new(new_cursor, 0));
        self.restyle_checked_lines();
        let updated = self.string().to_string();
        self.ivars().state.borrow_mut().update_active_note_text(&updated);
        self.notify_parent_redraw();
    }
}

// ============================================================================
// MAIN STICKY NOTE CANVAS VIEW (Paper Drawing + Hover Chrome + Free Drag)
// ============================================================================

pub struct StandByViewIvars {
    state: SharedState,
    drag: RefCell<DragState>,
    tracking_area: RefCell<Option<Retained<NSTrackingArea>>>,
    vfx_view: RefCell<Option<Retained<NSVisualEffectView>>>,
    scroll_view: RefCell<Option<Retained<NSScrollView>>>,
    text_view: RefCell<Option<Retained<StickyTextView>>>,
    hotkey_queue: HotkeyQueue,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "StandByStickyView"]
    #[ivars = StandByViewIvars]
    pub struct StandByView;

    impl StandByView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty_rect: CGRect) {
            let bounds = self.bounds();
            let mut state = self.ivars().state.borrow_mut();
            render_sticky(&mut state, bounds.size.width, bounds.size.height);
        }

        #[unsafe(method(updateTrackingAreas))]
        fn update_tracking_areas(&self) {
            unsafe {
                let _: () = msg_send![super(self), updateTrackingAreas];
            }
            if let Some(old) = self.ivars().tracking_area.borrow_mut().take() {
                self.removeTrackingArea(&old);
            }
            let opts = NSTrackingAreaOptions::MouseEnteredAndExited
                | NSTrackingAreaOptions::MouseMoved
                | NSTrackingAreaOptions::ActiveAlways
                | NSTrackingAreaOptions::InVisibleRect;
            let area = unsafe {
                NSTrackingArea::initWithRect_options_owner_userInfo(
                    NSTrackingArea::alloc(),
                    self.bounds(),
                    opts,
                    Some(self),
                    None,
                )
            };
            self.addTrackingArea(&area);
            *self.ivars().tracking_area.borrow_mut() = Some(area);
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, event: &NSEvent) {
            let pt = self.convertPoint_fromView(event.locationInWindow(), None);
            {
                let mut st = self.ivars().state.borrow_mut();
                st.is_hovered = true;
                st.cursor_x = pt.x;
                st.cursor_y = pt.y;
            }
            self.setNeedsDisplay(true);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            {
                let mut st = self.ivars().state.borrow_mut();
                st.is_hovered = false;
                st.cursor_x = -1.0;
                st.cursor_y = -1.0;
            }
            self.setNeedsDisplay(true);
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            let pt = self.convertPoint_fromView(event.locationInWindow(), None);
            {
                let mut st = self.ivars().state.borrow_mut();
                st.is_hovered = true;
                st.cursor_x = pt.x;
                st.cursor_y = pt.y;
            }
            self.setNeedsDisplay(true);
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let pt = self.convertPoint_fromView(event.locationInWindow(), None);
            let hit = {
                let mut st = self.ivars().state.borrow_mut();
                st.cursor_x = pt.x;
                st.cursor_y = pt.y;
                st.hit_test(pt.x, pt.y, false)
            };

            if let Some(action) = hit {
                self.perform_action(action);
                return;
            }

            if self.ivars().state.borrow().editing {
                self.perform_action(Action::BlurEditor);
            }

            if let Some(win) = self.window() {
                let mut drag = self.ivars().drag.borrow_mut();
                drag.dragging = true;
                drag.start_mouse = NSEvent::mouseLocation();
                drag.start_origin = win.frame().origin;
            }
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            let pt = self.convertPoint_fromView(event.locationInWindow(), None);
            let hit = {
                let mut st = self.ivars().state.borrow_mut();
                st.cursor_x = pt.x;
                st.cursor_y = pt.y;
                st.hit_test(pt.x, pt.y, true)
            };
            if let Some(action) = hit {
                self.perform_action(action);
            }
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, _event: &NSEvent) {
            let (dragging, start_mouse, start_origin) = {
                let d = self.ivars().drag.borrow();
                (d.dragging, d.start_mouse, d.start_origin)
            };
            if !dragging {
                return;
            }
            if let Some(win) = self.window() {
                let cur = NSEvent::mouseLocation();
                let new_origin = CGPoint::new(
                    start_origin.x + (cur.x - start_mouse.x),
                    start_origin.y + (cur.y - start_mouse.y),
                );
                win.setFrameOrigin(new_origin);
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            let was_dragging = {
                let mut d = self.ivars().drag.borrow_mut();
                let w = d.dragging;
                d.dragging = false;
                w
            };
            if was_dragging {
                if let Some(win) = self.window() {
                    let origin = win.frame().origin;
                    let mut st = self.ivars().state.borrow_mut();
                    st.config.window_x = Some(origin.x);
                    st.config.window_y = Some(origin.y);
                    st.save_config();
                }
            }
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            let dx = event.scrollingDeltaX();
            let dy = event.scrollingDeltaY();
            let threshold = if event.hasPreciseScrollingDeltas() { 26.0 } else { 1.5 };

            let mut view_action: Option<Action> = None;
            let mut scrolled = false;

            {
                let mut d = self.ivars().drag.borrow_mut();
                d.scroll_accum_x += dx;
                d.scroll_accum_y += dy;

                if d.scroll_accum_x.abs() >= threshold
                    && d.scroll_accum_x.abs() > d.scroll_accum_y.abs()
                {
                    d.scroll_accum_x = 0.0;
                    d.scroll_accum_y = 0.0;
                    let st = self.ivars().state.borrow();
                    if !st.config.size_preset.is_pill() {
                        view_action = Some(Action::SetView(st.config.view_mode.toggle()));
                    }
                } else if d.scroll_accum_y.abs() >= threshold {
                    let down = d.scroll_accum_y < 0.0;
                    d.scroll_accum_y = 0.0;
                    d.scroll_accum_x = 0.0;
                    let mut st = self.ivars().state.borrow_mut();
                    if st.config.view_mode == ViewMode::Stack {
                        let max_rows = st.notes.len().div_ceil(2).saturating_sub(1);
                        if down {
                            st.stack_scroll = (st.stack_scroll + 1).min(max_rows);
                        } else {
                            st.stack_scroll = st.stack_scroll.saturating_sub(1);
                        }
                        scrolled = true;
                    }
                }
            }

            if let Some(act) = view_action {
                self.perform_action(act);
            } else if scrolled {
                self.setNeedsDisplay(true);
            }
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            let key_code = event.keyCode();
            let mods = event.modifierFlags();
            let is_cmd = mods.contains(NSEventModifierFlags::Command);
            let chars = event
                .charactersIgnoringModifiers()
                .map(|s| s.to_string())
                .unwrap_or_default();

            if is_cmd {
                match chars.to_lowercase().as_str() {
                    "c" => {
                        self.perform_action(Action::CopyActiveNote);
                        return;
                    }
                    "v" => {
                        self.perform_action(Action::PasteAsNewNote);
                        return;
                    }
                    "n" => {
                        self.perform_action(Action::NewNote);
                        return;
                    }
                    "=" | "+" => {
                        self.perform_action(Action::IncreaseFontSize);
                        return;
                    }
                    "-" => {
                        self.perform_action(Action::DecreaseFontSize);
                        return;
                    }
                    "0" => {
                        self.perform_action(Action::ResetFontSize);
                        return;
                    }
                    "l" => {
                        self.perform_action(Action::ToggleChecklist);
                        return;
                    }
                    _ => {}
                }
            }

            let action = match key_code {
                53 => Some(Action::HideWindow),
                36 | 76 => Some(Action::FocusEditor),
                123 => Some(Action::PrevNote),
                124 => Some(Action::NextNote),
                _ => match chars.to_lowercase().as_str() {
                    "n" => Some(Action::NewNote),
                    "m" => Some(Action::ToggleNightMode),
                    "c" => Some(Action::CycleColor),
                    "f" => Some(Action::CycleHandwriting),
                    "+" | "=" => Some(Action::IncreaseFontSize),
                    "-" => Some(Action::DecreaseFontSize),
                    "t" => Some(Action::CycleOpacity),
                    "g" => Some(Action::ToggleClickThrough),
                    "s" => Some(Action::ToggleSound),
                    "p" => Some(Action::TogglePill),
                    "h" => Some(Action::HideWindow),
                    "0" => Some(Action::SetSize(SizePreset::Pill)),
                    "1" => Some(Action::SetSize(SizePreset::Compact)),
                    "2" => Some(Action::SetSize(SizePreset::Standard)),
                    "3" => Some(Action::SetSize(SizePreset::Large)),
                    _ => None,
                },
            };

            if let Some(act) = action {
                self.perform_action(act);
            }
        }

        #[unsafe(method(onTick:))]
        fn on_tick(&self, _timer: &NSTimer) {
            let mut queued = Vec::new();
            if let Ok(mut q) = self.ivars().hotkey_queue.lock() {
                while let Some(a) = q.pop_front() {
                    queued.push(a);
                }
            }
            for act in queued {
                self.perform_action(act);
            }

            let (dirty, sound_cue) = {
                let mut st = self.ivars().state.borrow_mut();
                let d = st.tick();
                let cue = st.pending_sound.take();
                (d, cue)
            };
            if let Some(cue) = sound_cue {
                self.play_feedback(cue);
            }
            if dirty {
                self.apply_pending_window_ops();
                self.setNeedsDisplay(true);
            }
        }
    }
);

impl StandByView {
    pub fn new(
        mtm: MainThreadMarker,
        frame: CGRect,
        state: SharedState,
        vfx_view: Retained<NSVisualEffectView>,
        hotkey_queue: HotkeyQueue,
    ) -> Retained<Self> {
        let (preset, font_size, style) = {
            let st = state.borrow();
            (
                st.config.size_preset,
                st.config.font_size,
                st.config.handwriting,
            )
        };
        let layout = note_layout(frame.size.width, frame.size.height, preset, font_size, style);
        let editor_frame = CGRect::new(
            CGPoint::new(layout.text_x, layout.text_y),
            CGSize::new(layout.text_w, layout.text_h),
        );

        let scroll_view = NSScrollView::initWithFrame(mtm.alloc::<NSScrollView>(), editor_frame);
        scroll_view.setBorderType(NSBorderType::NoBorder);
        scroll_view.setDrawsBackground(false);
        scroll_view.contentView().setDrawsBackground(false);
        scroll_view.setHasVerticalScroller(true);
        scroll_view.setHasHorizontalScroller(false);
        scroll_view.setAutohidesScrollers(true);
        scroll_view.setScrollerStyle(NSScrollerStyle::Overlay);

        let text_bounds = CGRect::new(
            CGPoint::new(0.0, 0.0),
            CGSize::new(layout.text_w, layout.text_h),
        );
        let text_view =
            StickyTextView::new(mtm, text_bounds, Rc::clone(&state), Arc::clone(&hotkey_queue));
        scroll_view.setDocumentView(Some(&text_view));

        let this = mtm.alloc::<Self>().set_ivars(StandByViewIvars {
            state,
            drag: RefCell::new(DragState::default()),
            tracking_area: RefCell::new(None),
            vfx_view: RefCell::new(Some(vfx_view)),
            scroll_view: RefCell::new(Some(scroll_view.clone())),
            text_view: RefCell::new(Some(text_view)),
            hotkey_queue,
        });
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        view.addSubview(&scroll_view);
        view.sync_editor_content();
        view.sync_editor_layout_and_style();
        view
    }

    fn play_feedback(&self, cue: SoundCue) {
        let performer = NSHapticFeedbackManager::defaultPerformer();
        performer.performFeedbackPattern_performanceTime(
            NSHapticFeedbackPattern::Generic,
            NSHapticFeedbackPerformanceTime::Now,
        );

        let sound_on = self.ivars().state.borrow().config.sound_enabled;
        if !sound_on {
            return;
        }
        let (sound_name, volume) = match cue {
            SoundCue::Tap => ("Pop", 0.30),
            SoundCue::Add => ("Tink", 0.32),
            SoundCue::Flip => ("Pop", 0.24),
            SoundCue::Copy => ("Glass", 0.28),
        };
        let ns_name = NSString::from_str(sound_name);
        if let Some(sound) = NSSound::soundNamed(&ns_name) {
            sound.setLoops(false);
            sound.stop();
            sound.setVolume(volume);
            sound.play();
        }
    }

    pub fn perform_action(&self, action: Action) {
        let sound_cue = {
            let mut st = self.ivars().state.borrow_mut();
            st.apply_action(action);
            st.pending_sound.take()
        };
        if let Some(cue) = sound_cue {
            self.play_feedback(cue);
        }
        self.apply_pending_window_ops();
        self.setNeedsDisplay(true);
    }

    fn make_sticky_mask_image(w: f64, h: f64, preset: SizePreset) -> Retained<NSImage> {
        let scale = 2.0f64;
        let pw = (w * scale).round() as isize;
        let ph = (h * scale).round() as isize;
        let color_space = unsafe { objc2_app_kit::NSCalibratedRGBColorSpace };
        let rep = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                pw,
                ph,
                8,
                4,
                true,
                false,
                color_space,
                0,
                0,
            )
        }
        .expect("mask bitmap rep");
        rep.setSize(CGSize::new(w, h));

        if let Some(base_ctx) = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep) {
            let cg = base_ctx.CGContext();
            let ctx = NSGraphicsContext::graphicsContextWithCGContext_flipped(&cg, true);
            ctx.saveGraphicsState();
            NSGraphicsContext::setCurrentContext(Some(&ctx));
            objc2_core_graphics::CGContext::translate_ctm(Some(&cg), 0.0, h);
            objc2_core_graphics::CGContext::scale_ctm(Some(&cg), 1.0, -1.0);

            NSColor::blackColor().setFill();
            if preset.is_pill() {
                let r = preset.corner_radius();
                let rect = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w, h));
                let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, r, r);
                path.fill();
            } else {
                let path =
                    sticky_note_silhouette(0.0, 0.0, w, h, preset.corner_radius(), preset.peel_curl());
                path.fill();
            }

            ctx.restoreGraphicsState();
            NSGraphicsContext::setCurrentContext(None);
        }

        let img = NSImage::initWithSize(NSImage::alloc(), CGSize::new(w, h));
        img.addRepresentation(&rep);
        img
    }

    fn sync_editor_content(&self) {
        let content = self.ivars().state.borrow().active_note().content.clone();
        if let Some(ref tv) = *self.ivars().text_view.borrow() {
            let current = tv.string().to_string();
            if current != content {
                tv.setString(&NSString::from_str(&content));
            }
        }
    }

    fn sync_editor_layout_and_style(&self) {
        let (preset, view_mode, night_mode, color, opacity, font_size, style) = {
            let st = self.ivars().state.borrow();
            (
                st.config.size_preset,
                st.config.view_mode,
                st.config.night_mode,
                st.active_paper_color(),
                st.config.opacity,
                st.config.font_size,
                st.config.handwriting,
            )
        };

        let show_editor = !preset.is_pill() && view_mode == ViewMode::Note;
        let (w, h) = preset.dimensions();
        let layout = note_layout(w, h, preset, font_size, style);
        let theme = PaperTheme::resolve(night_mode, color, opacity);

        if let Some(ref sv) = *self.ivars().scroll_view.borrow() {
            sv.setHidden(!show_editor);
            if show_editor {
                sv.setFrame(CGRect::new(
                    CGPoint::new(layout.text_x, layout.text_y),
                    CGSize::new(layout.text_w, layout.text_h),
                ));
            }
        }

        if let Some(ref tv) = *self.ivars().text_view.borrow() {
            if show_editor {
                tv.setMinSize(CGSize::new(layout.text_w, layout.text_h));
                let cur_h = tv.frame().size.height.max(layout.text_h);
                tv.setFrame(CGRect::new(
                    CGPoint::new(0.0, 0.0),
                    CGSize::new(layout.text_w, cur_h),
                ));
                unsafe {
                    let container: Option<Retained<objc2_app_kit::NSTextContainer>> =
                        msg_send![&**tv, textContainer];
                    if let Some(tc) = container {
                        tc.setContainerSize(CGSize::new(layout.text_w, 10_000_000.0));
                    }
                }
                tv.apply_paper_style(&theme, style, layout.font_size, layout.line_height);
            }
        }
    }

    fn apply_pending_window_ops(&self) {
        let (
            resize_preset,
            should_show,
            should_hide,
            sync_ct,
            ct_val,
            focus_ed,
            blur_ed,
            sync_content,
            sync_style,
            do_copy,
            do_paste_new,
            do_toggle_checklist,
            is_ghost,
        ) = {
            let mut st = self.ivars().state.borrow_mut();
            let r = if st.pending_resize {
                st.pending_resize = false;
                Some(st.config.size_preset)
            } else {
                None
            };
            let s = st.pending_show;
            st.pending_show = false;
            let h = st.pending_hide;
            st.pending_hide = false;
            let sc = st.pending_click_through_sync;
            st.pending_click_through_sync = false;
            let cv = st.click_through;
            let fe = st.pending_focus_editor;
            st.pending_focus_editor = false;
            let be = st.pending_blur_editor;
            st.pending_blur_editor = false;
            let scon = st.pending_sync_editor_content;
            st.pending_sync_editor_content = false;
            let ssty = st.pending_sync_editor_style;
            st.pending_sync_editor_style = false;
            let cp = st.pending_copy_to_pasteboard;
            st.pending_copy_to_pasteboard = false;
            let pn = st.pending_paste_new_note;
            st.pending_paste_new_note = false;
            let tc = st.pending_toggle_checklist;
            st.pending_toggle_checklist = false;
            let ghost = st.config.opacity < 0.35;
            (r, s, h, sc, cv, fe, be, scon, ssty, cp, pn, tc, ghost)
        };

        if do_copy {
            let txt = self.ivars().state.borrow().active_note().content.clone();
            let pb = NSPasteboard::generalPasteboard();
            pb.clearContents();
            unsafe {
                pb.setString_forType(&NSString::from_str(&txt), NSPasteboardTypeString);
            }
        }

        if do_paste_new {
            let pb = NSPasteboard::generalPasteboard();
            if let Some(pasted) = unsafe { pb.stringForType(NSPasteboardTypeString) } {
                let s = pasted.to_string();
                if !s.trim().is_empty() {
                    self.ivars().state.borrow_mut().create_note_with_content(&s);
                    self.apply_pending_window_ops();
                    self.setNeedsDisplay(true);
                    return;
                }
            }
        }

        if let Some(ref vfx) = *self.ivars().vfx_view.borrow() {
            vfx.setHidden(is_ghost);
        }

        if let Some(preset) = resize_preset {
            let (nw, nh) = preset.dimensions();
            if let Some(win) = self.window() {
                let old = win.frame();
                let new_x = old.origin.x + (old.size.width - nw);
                let new_y = old.origin.y + (old.size.height - nh);
                let new_frame = CGRect::new(CGPoint::new(new_x, new_y), CGSize::new(nw, nh));
                win.setFrame_display_animate(new_frame, true, true);

                if let Some(ref vfx) = *self.ivars().vfx_view.borrow() {
                    vfx.setFrame(CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(nw, nh)));
                    let mask = Self::make_sticky_mask_image(nw, nh, preset);
                    vfx.setMaskImage(Some(&mask));
                }
                win.invalidateShadow();

                let mut st = self.ivars().state.borrow_mut();
                st.config.window_x = Some(new_x);
                st.config.window_y = Some(new_y);
                st.save_config();
            }
        }

        if sync_content {
            self.sync_editor_content();
        }
        if sync_style || resize_preset.is_some() || sync_content {
            self.sync_editor_layout_and_style();
        } else {
            // Defense-in-depth: ensure the embedded NSTextView is never visible in Stack or Pill views
            let show_editor = {
                let st = self.ivars().state.borrow();
                !st.config.size_preset.is_pill() && st.config.view_mode == ViewMode::Note
            };
            if let Some(ref sv) = *self.ivars().scroll_view.borrow() {
                if sv.isHidden() == show_editor {
                    sv.setHidden(!show_editor);
                }
            }
        }

        if sync_ct {
            if let Some(win) = self.window() {
                win.setIgnoresMouseEvents(ct_val);
            }
        }

        if should_show {
            if let Some(win) = self.window() {
                win.orderFrontRegardless();
            }
        }

        if blur_ed {
            if let Some(win) = self.window() {
                win.makeFirstResponder(Some(self));
            }
        }

        if focus_ed {
            let mtm = MainThreadMarker::from(self);
            let app = NSApplication::sharedApplication(mtm);
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);
            if let Some(win) = self.window() {
                win.makeKeyAndOrderFront(None);
                if let Some(ref tv) = *self.ivars().text_view.borrow() {
                    win.makeFirstResponder(Some(&**tv));
                    let len = tv.string().length();
                    tv.setSelectedRange(NSRange::new(len, 0));
                }
            }
            self.ivars().state.borrow_mut().editing = true;
        }

        if do_toggle_checklist {
            let mtm = MainThreadMarker::from(self);
            let app = NSApplication::sharedApplication(mtm);
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);
            if let Some(win) = self.window() {
                win.makeKeyAndOrderFront(None);
                if let Some(ref tv) = *self.ivars().text_view.borrow() {
                    win.makeFirstResponder(Some(&**tv));
                    tv.toggle_checklist_current_lines();
                }
            }
            self.ivars().state.borrow_mut().editing = true;
        }

        if should_hide {
            if let Some(win) = self.window() {
                win.orderOut(None);
            }
        }
    }

    pub fn reset_position_top_right(&self, mtm: MainThreadMarker) {
        if let Some(win) = self.window() {
            let frame = win.frame();
            let origin = default_top_right_origin(mtm, frame.size.width, frame.size.height);
            win.setFrameOrigin(origin);
            win.orderFrontRegardless();
            let mut st = self.ivars().state.borrow_mut();
            st.config.window_x = Some(origin.x);
            st.config.window_y = Some(origin.y);
            st.save_config();
        }
    }
}

// ============================================================================
// MENU BAR CONTROLLER (Zero Dock Icon — Pure LSUIElement Accessory)
// ============================================================================

pub struct MenuHandlerIvars {
    panel: Retained<StandByPanel>,
    view: Retained<StandByView>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "StandByStickyMenuHandler"]
    #[ivars = MenuHandlerIvars]
    pub struct MenuHandler;

    unsafe impl NSObjectProtocol for MenuHandler {}

    impl MenuHandler {
        #[unsafe(method(toggleShow:))]
        fn toggle_show(&self, _sender: Option<&AnyObject>) {
            let panel = &self.ivars().panel;
            if panel.isVisible() {
                panel.orderOut(None);
            } else {
                panel.orderFrontRegardless();
            }
        }

        #[unsafe(method(newNote:))]
        fn new_note(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::NewNote);
        }

        #[unsafe(method(copyNote:))]
        fn copy_note(&self, _sender: Option<&AnyObject>) {
            self.ivars().view.perform_action(Action::CopyActiveNote);
        }

        #[unsafe(method(pasteAsNewNote:))]
        fn paste_as_new_note(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::PasteAsNewNote);
        }

        #[unsafe(method(toggleChecklist:))]
        fn toggle_checklist(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::ToggleChecklist);
        }

        #[unsafe(method(showNote:))]
        fn show_note(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::SetView(ViewMode::Note));
        }

        #[unsafe(method(showStack:))]
        fn show_stack(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::SetView(ViewMode::Stack));
        }

        #[unsafe(method(togglePill:))]
        fn toggle_pill(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::TogglePill);
        }

        #[unsafe(method(toggleClickThrough:))]
        fn toggle_click_through(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::ToggleClickThrough);
        }

        #[unsafe(method(cycleColor:))]
        fn cycle_color(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::CycleColor);
        }

        #[unsafe(method(cycleHandwriting:))]
        fn cycle_handwriting(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::CycleHandwriting);
        }

        #[unsafe(method(setNoteworthy:))]
        fn set_noteworthy(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::SetHandwriting(HandwritingStyle::Noteworthy));
        }

        #[unsafe(method(setBradleyHand:))]
        fn set_bradley_hand(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::SetHandwriting(HandwritingStyle::BradleyHand));
        }

        #[unsafe(method(setMarkerFelt:))]
        fn set_marker_felt(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::SetHandwriting(HandwritingStyle::MarkerFelt));
        }

        #[unsafe(method(setChalkboard:))]
        fn set_chalkboard(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::SetHandwriting(HandwritingStyle::Chalkboard));
        }

        #[unsafe(method(setSnell:))]
        fn set_snell(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::SetHandwriting(HandwritingStyle::SnellRoundhand));
        }

        #[unsafe(method(setRounded:))]
        fn set_rounded(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::SetHandwriting(HandwritingStyle::Rounded));
        }

        #[unsafe(method(largerText:))]
        fn larger_text(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::IncreaseFontSize);
        }

        #[unsafe(method(smallerText:))]
        fn smaller_text(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::DecreaseFontSize);
        }

        #[unsafe(method(resetTextSize:))]
        fn reset_text_size(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::ResetFontSize);
        }

        #[unsafe(method(toggleNightMode:))]
        fn toggle_night_mode(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::ToggleNightMode);
        }

        #[unsafe(method(cycleOpacity:))]
        fn cycle_opacity(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::CycleOpacity);
        }

        #[unsafe(method(resetPosition:))]
        fn reset_position(&self, _sender: Option<&AnyObject>) {
            let mtm = MainThreadMarker::from(self);
            self.ivars().view.reset_position_top_right(mtm);
        }

        #[unsafe(method(quitApp:))]
        fn quit_app(&self, _sender: Option<&AnyObject>) {
            let mtm = MainThreadMarker::from(self);
            let app = NSApplication::sharedApplication(mtm);
            app.terminate(None);
        }
    }
);

impl MenuHandler {
    fn new(
        mtm: MainThreadMarker,
        panel: Retained<StandByPanel>,
        view: Retained<StandByView>,
    ) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(MenuHandlerIvars { panel, view });
        unsafe { msg_send![super(this), init] }
    }
}

fn default_top_right_origin(mtm: MainThreadMarker, w: f64, h: f64) -> CGPoint {
    if let Some(screen) = NSScreen::mainScreen(mtm) {
        let vis = screen.visibleFrame();
        CGPoint::new(
            vis.origin.x + vis.size.width - w - 24.0,
            vis.origin.y + vis.size.height - h - 24.0,
        )
    } else {
        CGPoint::new(960.0, 560.0)
    }
}

fn add_menu_item(
    mtm: MainThreadMarker,
    menu: &NSMenu,
    title: &str,
    action: objc2::runtime::Sel,
    target: &MenuHandler,
) {
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            mtm.alloc::<NSMenuItem>(),
            &NSString::from_str(title),
            Some(action),
            &NSString::from_str(""),
        )
    };
    unsafe {
        item.setTarget(Some(target));
    }
    menu.addItem(&item);
}

fn setup_hidden_edit_menu(mtm: MainThreadMarker, app: &NSApplication) {
    let main_menu = NSMenu::new(mtm);
    let edit_holder = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            mtm.alloc::<NSMenuItem>(),
            &NSString::from_str("Edit"),
            None,
            &NSString::from_str(""),
        )
    };
    let edit_menu = NSMenu::initWithTitle(mtm.alloc::<NSMenu>(), &NSString::from_str("Edit"));
    let pairs = [
        ("Undo", sel!(undo:), "z"),
        ("Redo", sel!(redo:), "Z"),
        ("Cut", sel!(cut:), "x"),
        ("Copy", sel!(copy:), "c"),
        ("Paste", sel!(pasteAsPlainText:), "v"),
        ("Select All", sel!(selectAll:), "a"),
    ];
    for (title, action, key) in pairs {
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                mtm.alloc::<NSMenuItem>(),
                &NSString::from_str(title),
                Some(action),
                &NSString::from_str(key),
            )
        };
        edit_menu.addItem(&item);
    }
    edit_holder.setSubmenu(Some(&edit_menu));
    main_menu.addItem(&edit_holder);
    app.setMainMenu(Some(&main_menu));
}

fn setup_global_hotkeys(queue: HotkeyQueue) -> Option<GlobalHotKeyManager> {
    let manager = GlobalHotKeyManager::new().ok()?;
    let mods = Modifiers::SUPER | Modifiers::SHIFT;

    let hk_new = HotKey::new(Some(mods), Code::KeyN);
    let hk_ghost = HotKey::new(Some(mods), Code::KeyG);
    let hk_pill = HotKey::new(Some(mods), Code::KeyK);

    let new_id = hk_new.id();
    let ghost_id = hk_ghost.id();
    let pill_id = hk_pill.id();

    let _ = manager.register(hk_new);
    let _ = manager.register(hk_ghost);
    let _ = manager.register(hk_pill);

    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state != HotKeyState::Pressed {
            return;
        }
        let act = if event.id == new_id {
            Some(Action::NewNote)
        } else if event.id == ghost_id {
            Some(Action::ToggleClickThrough)
        } else if event.id == pill_id {
            Some(Action::TogglePill)
        } else {
            None
        };
        if let Some(a) = act {
            if let Ok(mut q) = queue.lock() {
                q.push_back(a);
            }
        }
    }));

    Some(manager)
}

pub fn run_app() {
    let mtm = MainThreadMarker::new().expect("StandBy Sticky must run on the main thread");
    let app = NSApplication::sharedApplication(mtm);

    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    setup_hidden_edit_menu(mtm, &app);

    let state = Rc::new(RefCell::new(AppState::new()));
    let (preset, win_x, win_y, opacity) = {
        let st = state.borrow();
        (
            st.config.size_preset,
            st.config.window_x,
            st.config.window_y,
            st.config.opacity,
        )
    };
    let (w, h) = preset.dimensions();
    let origin = match (win_x, win_y) {
        (Some(x), Some(y)) => CGPoint::new(x, y),
        _ => default_top_right_origin(mtm, w, h),
    };
    let frame = CGRect::new(origin, CGSize::new(w, h));

    let panel = StandByPanel::new(mtm, frame);

    let bounds = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w, h));
    let root = NSView::initWithFrame(mtm.alloc::<NSView>(), bounds);
    root.setWantsLayer(true);

    let vfx = NSVisualEffectView::initWithFrame(mtm.alloc::<NSVisualEffectView>(), bounds);
    vfx.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    vfx.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    vfx.setMaterial(NSVisualEffectMaterial::HUDWindow);
    vfx.setState(NSVisualEffectState::Active);
    vfx.setWantsLayer(true);

    if let Some(dark_app) = unsafe { NSAppearance::appearanceNamed(NSAppearanceNameVibrantDark) } {
        vfx.setAppearance(Some(&dark_app));
    }

    let mask = StandByView::make_sticky_mask_image(w, h, preset);
    vfx.setMaskImage(Some(&mask));
    vfx.setHidden(opacity < 0.35);

    let hotkey_queue: HotkeyQueue = Arc::new(Mutex::new(VecDeque::new()));
    let _hotkeys = setup_global_hotkeys(Arc::clone(&hotkey_queue));

    let standby_view = StandByView::new(mtm, bounds, state, vfx.clone(), hotkey_queue);
    root.addSubview(&vfx);
    root.addSubview(&standby_view);
    panel.setContentView(Some(&root));
    panel.invalidateShadow();

    let status_bar = NSStatusBar::systemStatusBar();
    let status_item: Retained<NSStatusItem> = status_bar.statusItemWithLength(-1.0);
    if let Some(btn) = status_item.button(mtm) {
        btn.setTitle(&NSString::from_str("Sticky"));
    }

    let handler = MenuHandler::new(mtm, panel.clone(), standby_view.clone());
    let menu = NSMenu::new(mtm);
    add_menu_item(mtm, &menu, "Show / Hide Sticky Note", sel!(toggleShow:), &handler);
    add_menu_item(mtm, &menu, "New Sticky Note  ⌘⇧N", sel!(newNote:), &handler);
    add_menu_item(mtm, &menu, "Copy Note", sel!(copyNote:), &handler);
    add_menu_item(mtm, &menu, "Paste as New Note", sel!(pasteAsNewNote:), &handler);
    add_menu_item(mtm, &menu, "Toggle Checklist  ⌘L", sel!(toggleChecklist:), &handler);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add_menu_item(mtm, &menu, "Active Note View", sel!(showNote:), &handler);
    add_menu_item(mtm, &menu, "Sticky Notes Stack", sel!(showStack:), &handler);
    menu.addItem(&NSMenuItem::separatorItem(mtm));

    // Handwriting submenu right in the Menu Bar
    let hw_holder = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            mtm.alloc::<NSMenuItem>(),
            &NSString::from_str("Handwriting Style"),
            None,
            &NSString::from_str(""),
        )
    };
    let hw_menu = NSMenu::initWithTitle(mtm.alloc::<NSMenu>(), &NSString::from_str("Handwriting Style"));
    add_menu_item(mtm, &hw_menu, "Noteworthy (Natural Pen)", sel!(setNoteworthy:), &handler);
    add_menu_item(mtm, &hw_menu, "Bradley Hand (Ballpoint)", sel!(setBradleyHand:), &handler);
    add_menu_item(mtm, &hw_menu, "Marker Felt (Felt-Tip)", sel!(setMarkerFelt:), &handler);
    add_menu_item(mtm, &hw_menu, "Chalkboard SE (Soft Note)", sel!(setChalkboard:), &handler);
    add_menu_item(mtm, &hw_menu, "Snell Roundhand (Cursive)", sel!(setSnell:), &handler);
    add_menu_item(mtm, &hw_menu, "SF Pro Rounded (Clean)", sel!(setRounded:), &handler);
    hw_holder.setSubmenu(Some(&hw_menu));
    menu.addItem(&hw_holder);

    add_menu_item(mtm, &menu, "Larger Text  ⌘+", sel!(largerText:), &handler);
    add_menu_item(mtm, &menu, "Smaller Text  ⌘−", sel!(smallerText:), &handler);
    add_menu_item(mtm, &menu, "Reset Text Size  ⌘0", sel!(resetTextSize:), &handler);
    menu.addItem(&NSMenuItem::separatorItem(mtm));

    add_menu_item(mtm, &menu, "Toggle Mini Pill  ⌘⇧K", sel!(togglePill:), &handler);
    add_menu_item(
        mtm,
        &menu,
        "Toggle Click-Through Ghost  ⌘⇧G",
        sel!(toggleClickThrough:),
        &handler,
    );
    add_menu_item(mtm, &menu, "Cycle Paper Color", sel!(cycleColor:), &handler);
    add_menu_item(mtm, &menu, "Toggle Night Mode", sel!(toggleNightMode:), &handler);
    add_menu_item(mtm, &menu, "Cycle Paper Opacity", sel!(cycleOpacity:), &handler);
    add_menu_item(mtm, &menu, "Reset Position", sel!(resetPosition:), &handler);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add_menu_item(mtm, &menu, "Quit Sticky", sel!(quitApp:), &handler);
    status_item.setMenu(Some(&menu));

    let timer = unsafe {
        NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
            0.066,
            &standby_view,
            sel!(onTick:),
            None,
            true,
        )
    };
    let run_loop = NSRunLoop::currentRunLoop();
    unsafe {
        run_loop.addTimer_forMode(&timer, NSDefaultRunLoopMode);
        run_loop.addTimer_forMode(&timer, NSRunLoopCommonModes);
    }

    let _keep_alive = (status_item, handler, timer, panel.clone(), _hotkeys);

    panel.orderFrontRegardless();
    app.run();
}

// ============================================================================
// 2x RETINA VISUAL PREVIEW & APP ICON GENERATORS
// ============================================================================

pub fn render_previews(out_dir: &str) {
    use objc2_app_kit::{
        NSBitmapImageFileType, NSBitmapImageRep, NSColorSpaceName, NSGraphicsContext,
    };

    let mtm = MainThreadMarker::new().expect("Must run on main thread");
    let _app = NSApplication::sharedApplication(mtm);
    let _ = std::fs::create_dir_all(out_dir);

    let seed_notes = |s: &mut AppState| {
        let initial_id = s.active_note_id;
        let _ = s.db.delete_note(initial_id);
        let n1 = s
            .db
            .create_note(
                "Today's Sticky\n☑ Pick StandBy Gold paper\n☐ Type 1. + Enter for auto-list\n☐ Click boxes to tick off\n1. Ship native macOS build",
                PaperColor::Gold.as_str(),
            )
            .unwrap();
        let _n2 = s
            .db
            .create_note(
                "Design Notes\nCompact square pad stays neatly pinned over apps without blocking your screen.",
                PaperColor::Mint.as_str(),
            )
            .unwrap();
        let _n3 = s
            .db
            .create_note(
                "Quick Commands\ncargo run --release\n⌘⇧N new · ⌘⇧K pill · ⌘⇧G ghost",
                PaperColor::IceBlue.as_str(),
            )
            .unwrap();
        let _n4 = s
            .db
            .create_note(
                "Evening Errands\nPick up oat milk & fresh coffee beans.",
                PaperColor::Crimson.as_str(),
            )
            .unwrap();
        s.reload_notes();
        s.active_note_id = n1.id;
        s.config.active_note_id = Some(n1.id);
    };

    let scenarios: Vec<(&str, SizePreset, Box<dyn Fn(&mut AppState)>)> = vec![
        (
            "note-gold-rest",
            SizePreset::Standard,
            Box::new(move |s| {
                seed_notes(s);
                s.config.view_mode = ViewMode::Note;
                s.config.handwriting = HandwritingStyle::Noteworthy;
                s.config.font_size = 15.0;
                s.config.opacity = 0.96;
                s.hover_alpha = 0.0;
            }),
        ),
        (
            "note-gold-hover",
            SizePreset::Standard,
            Box::new(move |s| {
                seed_notes(s);
                s.config.view_mode = ViewMode::Note;
                s.config.handwriting = HandwritingStyle::Noteworthy;
                s.config.font_size = 15.0;
                s.config.opacity = 0.96;
                s.hover_alpha = 1.0;
            }),
        ),
        (
            "note-mint-bradley",
            SizePreset::Standard,
            Box::new(move |s| {
                seed_notes(s);
                s.config.view_mode = ViewMode::Note;
                s.config.handwriting = HandwritingStyle::BradleyHand;
                s.config.font_size = 16.5;
                if let Some(n) = s.notes.iter().find(|n| n.color == "mint").map(|n| n.id) {
                    s.active_note_id = n;
                }
                s.config.opacity = 0.96;
                s.hover_alpha = 1.0;
            }),
        ),
        (
            "note-sky-marker",
            SizePreset::Standard,
            Box::new(move |s| {
                seed_notes(s);
                s.config.view_mode = ViewMode::Note;
                s.config.handwriting = HandwritingStyle::MarkerFelt;
                s.config.font_size = 14.0;
                if let Some(n) = s.notes.iter().find(|n| n.color == "ice_blue").map(|n| n.id) {
                    s.active_note_id = n;
                }
                s.config.opacity = 0.96;
                s.hover_alpha = 0.0;
            }),
        ),
        (
            "note-ghost",
            SizePreset::Standard,
            Box::new(move |s| {
                seed_notes(s);
                s.config.view_mode = ViewMode::Note;
                s.config.handwriting = HandwritingStyle::Noteworthy;
                s.config.opacity = 0.22;
                s.click_through = true;
                s.hover_alpha = 1.0;
            }),
        ),
        (
            "note-night",
            SizePreset::Standard,
            Box::new(move |s| {
                seed_notes(s);
                s.config.view_mode = ViewMode::Note;
                s.config.night_mode = true;
                s.config.handwriting = HandwritingStyle::Noteworthy;
                s.config.opacity = 0.96;
                s.hover_alpha = 1.0;
            }),
        ),
        (
            "stack-view",
            SizePreset::Standard,
            Box::new(move |s| {
                seed_notes(s);
                s.config.view_mode = ViewMode::Stack;
                s.config.opacity = 0.96;
                s.hover_alpha = 1.0;
            }),
        ),
        (
            "mini-pill",
            SizePreset::Pill,
            Box::new(move |s| {
                seed_notes(s);
                s.config.size_preset = SizePreset::Pill;
                s.config.opacity = 0.96;
            }),
        ),
    ];

    let scale = 2.0f64;

    for (name, preset, setup) in scenarios {
        let (w, h) = preset.dimensions();
        let pw = (w * scale) as isize;
        let ph = (h * scale) as isize;

        let mut st = AppState::new_preview();
        st.config.size_preset = preset;
        setup(&mut st);

        let color_space: &NSColorSpaceName = unsafe { objc2_app_kit::NSCalibratedRGBColorSpace };
        let rep = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                pw,
                ph,
                8,
                4,
                true,
                false,
                color_space,
                0,
                0,
            )
        }
        .expect("bitmap rep");
        rep.setSize(CGSize::new(w, h));

        if let Some(base_ctx) = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep) {
            let cg = base_ctx.CGContext();
            let flipped_ctx = NSGraphicsContext::graphicsContextWithCGContext_flipped(&cg, true);
            flipped_ctx.saveGraphicsState();
            NSGraphicsContext::setCurrentContext(Some(&flipped_ctx));

            objc2_core_graphics::CGContext::translate_ctm(Some(&cg), 0.0, h);
            objc2_core_graphics::CGContext::scale_ctm(Some(&cg), 1.0, -1.0);

            render_sticky(&mut st, w, h);

            flipped_ctx.restoreGraphicsState();
            NSGraphicsContext::setCurrentContext(None);
        }

        let props: Retained<NSDictionary<objc2_app_kit::NSBitmapImageRepPropertyKey, AnyObject>> =
            NSDictionary::new();
        if let Some(png) =
            unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &props) }
        {
            let path = format!("{}/{}.png", out_dir, name);
            let bytes = unsafe { png.as_bytes_unchecked() };
            let _ = std::fs::write(&path, bytes);
        }
    }
}

pub fn render_app_icon(out_path: &str) {
    use crate::icons::*;
    use objc2_app_kit::{
        NSBitmapImageFileType, NSBitmapImageRep, NSColorSpaceName, NSGraphicsContext,
    };

    let mtm = MainThreadMarker::new().expect("Must run on main thread");
    let _app = NSApplication::sharedApplication(mtm);

    let sz = 1024.0f64;
    let color_space: &NSColorSpaceName = unsafe { objc2_app_kit::NSCalibratedRGBColorSpace };
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            sz as isize,
            sz as isize,
            8,
            4,
            true,
            false,
            color_space,
            0,
            0,
        )
    }
    .expect("icon bitmap rep");
    rep.setSize(CGSize::new(sz, sz));

    if let Some(base_ctx) = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep) {
        let cg = base_ctx.CGContext();
        let ctx = NSGraphicsContext::graphicsContextWithCGContext_flipped(&cg, true);
        ctx.saveGraphicsState();
        NSGraphicsContext::setCurrentContext(Some(&ctx));
        objc2_core_graphics::CGContext::translate_ctm(Some(&cg), 0.0, sz);
        objc2_core_graphics::CGContext::scale_ctm(Some(&cg), 1.0, -1.0);

        let pad = 96.0;
        let box_sz = sz - pad * 2.0;
        let r = 188.0;
        fill_rounded_rect(pad, pad, box_sz, box_sz, r, Rgba::new(0.032, 0.032, 0.038, 1.0));
        stroke_rounded_rect(
            pad + 3.0,
            pad + 3.0,
            box_sz - 6.0,
            box_sz - 6.0,
            r - 2.0,
            5.0,
            Rgba::new(1.0, 1.0, 1.0, 0.14),
        );

        let np = 204.0;
        let nw = sz - np * 2.0;
        let nh = sz - np * 2.0;
        let curl = 148.0;
        let theme = PaperTheme::resolve(false, PaperColor::Gold, 1.0);
        let sil = sticky_note_silhouette(np, np, nw, nh, 44.0, curl);

        ctx.saveGraphicsState();
        sil.addClip();
        fill_path_gradient(&sil, theme.paper_top, theme.paper_bottom, 90.0);

        let band = CGRect::new(CGPoint::new(np, np), CGSize::new(nw, 132.0));
        let band_p = NSBezierPath::bezierPathWithRect(band);
        fill_path_gradient(&band_p, theme.adhesive_top, theme.adhesive_bottom, 90.0);

        for (i, w_ratio) in [(0, 0.72), (1, 0.60), (2, 0.48)] {
            let ly = np + 228.0 + (i as f64) * 96.0;
            fill_rounded_rect(
                np + 64.0,
                ly,
                (nw - 128.0) * w_ratio,
                28.0,
                14.0,
                theme.ink_primary.with_alpha(0.72),
            );
        }
        ctx.restoreGraphicsState();

        draw_peeled_corner_flap(
            np,
            np,
            nw,
            nh,
            curl,
            theme.curl_light,
            theme.curl_shade,
            theme.curl_border,
            theme.curl_shadow,
        );

        ctx.restoreGraphicsState();
        NSGraphicsContext::setCurrentContext(None);
    }

    let props: Retained<NSDictionary<objc2_app_kit::NSBitmapImageRepPropertyKey, AnyObject>> =
        NSDictionary::new();
    if let Some(png) =
        unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &props) }
    {
        let bytes = unsafe { png.as_bytes_unchecked() };
        let _ = std::fs::write(out_path, bytes);
    }
}
