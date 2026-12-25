use crate::db::{Database, StickyNote};
use std::time::{Duration, Instant};

pub const MIN_FONT_SIZE: f64 = 10.0;
pub const MAX_FONT_SIZE: f64 = 26.0;
pub const DEFAULT_FONT_SIZE: f64 = 15.0;
pub const FONT_SIZE_STEP: f64 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Note,
    Stack,
}

impl ViewMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ViewMode::Note => "note",
            ViewMode::Stack => "stack",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "stack" => ViewMode::Stack,
            _ => ViewMode::Note,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            ViewMode::Note => ViewMode::Stack,
            ViewMode::Stack => ViewMode::Note,
        }
    }
}

/// 6 curated native macOS handwriting & stationery typography styles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandwritingStyle {
    Noteworthy,
    BradleyHand,
    MarkerFelt,
    Chalkboard,
    SnellRoundhand,
    Rounded,
}

impl HandwritingStyle {
    #[allow(dead_code)]
    pub const ALL: [HandwritingStyle; 6] = [
        HandwritingStyle::Noteworthy,
        HandwritingStyle::BradleyHand,
        HandwritingStyle::MarkerFelt,
        HandwritingStyle::Chalkboard,
        HandwritingStyle::SnellRoundhand,
        HandwritingStyle::Rounded,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Noteworthy => "noteworthy",
            Self::BradleyHand => "bradley_hand",
            Self::MarkerFelt => "marker_felt",
            Self::Chalkboard => "chalkboard",
            Self::SnellRoundhand => "snell_roundhand",
            Self::Rounded => "rounded",
        }
    }

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Noteworthy => "Noteworthy",
            Self::BradleyHand => "Bradley Hand",
            Self::MarkerFelt => "Marker Felt",
            Self::Chalkboard => "Chalkboard SE",
            Self::SnellRoundhand => "Snell Cursive",
            Self::Rounded => "SF Rounded",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "bradley_hand" => Self::BradleyHand,
            "marker_felt" => Self::MarkerFelt,
            "chalkboard" => Self::Chalkboard,
            "snell_roundhand" => Self::SnellRoundhand,
            "rounded" => Self::Rounded,
            _ => Self::Noteworthy,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Noteworthy => Self::BradleyHand,
            Self::BradleyHand => Self::MarkerFelt,
            Self::MarkerFelt => Self::Chalkboard,
            Self::Chalkboard => Self::SnellRoundhand,
            Self::SnellRoundhand => Self::Rounded,
            Self::Rounded => Self::Noteworthy,
        }
    }

    /// Per-font optical size tweak so all 6 handwriting styles feel visually balanced at the same pt setting.
    pub fn optical_scale(self) -> f64 {
        match self {
            Self::Noteworthy => 1.00,
            Self::BradleyHand => 1.12,
            Self::MarkerFelt => 1.04,
            Self::Chalkboard => 0.98,
            Self::SnellRoundhand => 1.24,
            Self::Rounded => 0.94,
        }
    }

    /// Line-height ratio relative to the user's chosen font size so ruled paper lines match every style cleanly.
    pub fn line_height_ratio(self) -> f64 {
        match self {
            Self::SnellRoundhand => 1.54,
            Self::BradleyHand => 1.48,
            Self::Noteworthy => 1.50,
            Self::MarkerFelt => 1.46,
            Self::Chalkboard => 1.46,
            Self::Rounded => 1.44,
        }
    }
}

/// Exact StandBy 7-color palette — starts at StandBy Gold (`#C69A34`) as the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaperColor {
    Gold,
    White,
    Orange,
    IceBlue,
    Mint,
    Lavender,
    Crimson,
}

impl PaperColor {
    pub fn as_str(self) -> &'static str {
        match self {
            PaperColor::Gold => "gold",
            PaperColor::White => "white",
            PaperColor::Orange => "orange",
            PaperColor::IceBlue => "ice_blue",
            PaperColor::Mint => "mint",
            PaperColor::Lavender => "lavender",
            PaperColor::Crimson => "crimson",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "white" => PaperColor::White,
            "orange" => PaperColor::Orange,
            "ice_blue" => PaperColor::IceBlue,
            "mint" => PaperColor::Mint,
            "lavender" => PaperColor::Lavender,
            "crimson" => PaperColor::Crimson,
            _ => PaperColor::Gold,
        }
    }

    pub fn next(self) -> Self {
        match self {
            PaperColor::Gold => PaperColor::White,
            PaperColor::White => PaperColor::Orange,
            PaperColor::Orange => PaperColor::IceBlue,
            PaperColor::IceBlue => PaperColor::Mint,
            PaperColor::Mint => PaperColor::Lavender,
            PaperColor::Lavender => PaperColor::Crimson,
            PaperColor::Crimson => PaperColor::Gold,
        }
    }

    pub fn rgb(self) -> (f64, f64, f64) {
        match self {
            // Exact StandBy Gold #C69A34 rgb(198, 154, 52)
            PaperColor::Gold => (198.0 / 255.0, 154.0 / 255.0, 52.0 / 255.0),
            PaperColor::White => (0.961, 0.961, 0.969),    // Apple Off-White #F5F5F7
            PaperColor::Orange => (1.0, 0.624, 0.039),     // Apple Amber Orange #FF9F0A
            PaperColor::IceBlue => (0.392, 0.824, 1.0),    // Apple Ice Blue #64D2FF
            PaperColor::Mint => (0.188, 0.820, 0.345),     // Apple Green/Mint #30D158
            PaperColor::Lavender => (0.749, 0.353, 0.949), // Apple Purple #BF5AF2
            PaperColor::Crimson => (1.0, 0.231, 0.188),    // Apple Red #FF3B30
        }
    }
}

/// Exact same window dimensions as StandBy Kanban.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizePreset {
    Pill,
    Compact,
    Standard,
    Large,
}

impl SizePreset {
    pub fn as_str(self) -> &'static str {
        match self {
            SizePreset::Pill => "pill",
            SizePreset::Compact => "compact",
            SizePreset::Standard => "standard",
            SizePreset::Large => "large",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "pill" => SizePreset::Pill,
            "compact" => SizePreset::Compact,
            "large" => SizePreset::Large,
            _ => SizePreset::Standard,
        }
    }

    pub fn dimensions(self) -> (f64, f64) {
        match self {
            SizePreset::Pill => (260.0, 44.0),
            SizePreset::Compact => (228.0, 228.0),
            SizePreset::Standard => (268.0, 268.0),
            SizePreset::Large => (324.0, 324.0),
        }
    }

    pub fn corner_radius(self) -> f64 {
        match self {
            SizePreset::Pill => 22.0,
            SizePreset::Compact => 10.0,
            SizePreset::Standard => 12.0,
            SizePreset::Large => 14.0,
        }
    }

    pub fn peel_curl(self) -> f64 {
        match self {
            SizePreset::Pill => 0.0,
            SizePreset::Compact => 24.0,
            SizePreset::Standard => 28.0,
            SizePreset::Large => 34.0,
        }
    }

    /// Cycles strictly among the 3 square sticky sizes (`Compact → Standard → Large → Compact`).
    /// Mini Pill mode is handled exclusively by `Action::TogglePill` so the two buttons never conflict.
    pub fn next_square(self) -> Self {
        match self {
            SizePreset::Compact => SizePreset::Standard,
            SizePreset::Standard => SizePreset::Large,
            SizePreset::Large => SizePreset::Compact,
            SizePreset::Pill => SizePreset::Standard,
        }
    }

    pub fn is_pill(self) -> bool {
        matches!(self, SizePreset::Pill)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundCue {
    Tap,
    Add,
    Flip,
    Copy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    SetView(ViewMode),
    NewNote,
    SelectNote(i64),
    DeleteNote(i64),
    NextNote,
    PrevNote,
    FocusEditor,
    BlurEditor,
    CopyActiveNote,
    PasteAsNewNote,
    ToggleChecklist,
    ToggleNightMode,
    CycleColor,
    CycleHandwriting,
    SetHandwriting(HandwritingStyle),
    IncreaseFontSize,
    DecreaseFontSize,
    ResetFontSize,
    CycleOpacity,
    ToggleClickThrough,
    ToggleSound,
    CycleSize,
    TogglePill,
    SetSize(SizePreset),
    HideWindow,
}

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HitTarget {
    pub rect: Rect,
    pub action: Action,
    pub secondary_action: Option<Action>,
}

pub struct AppConfig {
    pub view_mode: ViewMode,
    pub night_mode: bool,
    pub default_color: PaperColor,
    pub handwriting: HandwritingStyle,
    pub font_size: f64,
    pub opacity: f64,
    pub size_preset: SizePreset,
    pub last_expanded_size: SizePreset,
    pub sound_enabled: bool,
    pub active_note_id: Option<i64>,
    pub window_x: Option<f64>,
    pub window_y: Option<f64>,
}

impl AppConfig {
    pub fn load(db: &Database) -> Self {
        let view_mode = db
            .get_setting("view_mode")
            .map(|s| ViewMode::from_str(&s))
            .unwrap_or(ViewMode::Note);
        let night_mode = db.get_setting("night_mode").as_deref() == Some("1");
        let default_color = db
            .get_setting("default_color")
            .map(|s| PaperColor::from_str(&s))
            .unwrap_or(PaperColor::Gold);
        let handwriting = db
            .get_setting("handwriting")
            .map(|s| HandwritingStyle::from_str(&s))
            .unwrap_or(HandwritingStyle::Noteworthy);
        let font_size = db
            .get_setting("font_size")
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(DEFAULT_FONT_SIZE)
            .clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        let opacity = db
            .get_setting("opacity")
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(0.96)
            .clamp(0.18, 0.98);
        let size_preset = db
            .get_setting("size_preset")
            .map(|s| SizePreset::from_str(&s))
            .unwrap_or(SizePreset::Standard);
        let last_expanded_size = db
            .get_setting("last_expanded_size")
            .map(|s| SizePreset::from_str(&s))
            .filter(|s| !s.is_pill())
            .unwrap_or(SizePreset::Standard);
        let sound_enabled = db.get_setting("sound_enabled").as_deref() != Some("0");
        let active_note_id = db
            .get_setting("active_note_id")
            .and_then(|s| s.parse::<i64>().ok());
        let window_x = db
            .get_setting("window_x")
            .and_then(|s| s.parse::<f64>().ok());
        let window_y = db
            .get_setting("window_y")
            .and_then(|s| s.parse::<f64>().ok());

        Self {
            view_mode,
            night_mode,
            default_color,
            handwriting,
            font_size,
            opacity,
            size_preset,
            last_expanded_size,
            sound_enabled,
            active_note_id,
            window_x,
            window_y,
        }
    }

    pub fn save(&self, db: &Database) {
        db.set_setting("view_mode", self.view_mode.as_str());
        db.set_setting("night_mode", if self.night_mode { "1" } else { "0" });
        db.set_setting("default_color", self.default_color.as_str());
        db.set_setting("handwriting", self.handwriting.as_str());
        db.set_setting("font_size", &format!("{:.1}", self.font_size));
        db.set_setting("opacity", &format!("{:.2}", self.opacity));
        db.set_setting("size_preset", self.size_preset.as_str());
        db.set_setting("last_expanded_size", self.last_expanded_size.as_str());
        db.set_setting("sound_enabled", if self.sound_enabled { "1" } else { "0" });
        if let Some(id) = self.active_note_id {
            db.set_setting("active_note_id", &id.to_string());
        }
        if let Some(x) = self.window_x {
            db.set_setting("window_x", &format!("{:.1}", x));
        }
        if let Some(y) = self.window_y {
            db.set_setting("window_y", &format!("{:.1}", y));
        }
    }
}

pub struct AppState {
    pub db: Database,
    pub config: AppConfig,
    pub notes: Vec<StickyNote>,
    pub active_note_id: i64,

    // Editing & feedback state
    pub editing: bool,
    pub copy_flash_secs: f64,
    pub render_text_in_canvas: bool,

    // Click-through Ghost transparency state
    pub click_through: bool,
    pre_click_through_opacity: Option<f64>,

    // Stack scroll offset (in rows)
    pub stack_scroll: usize,

    // Hover & animation state
    pub is_hovered: bool,
    pub hover_alpha: f64,
    pub cursor_x: f64,
    pub cursor_y: f64,
    pub hit_targets: Vec<HitTarget>,

    // Pending native AppKit window / editor operations
    pub pending_show: bool,
    pub pending_hide: bool,
    pub pending_resize: bool,
    pub pending_click_through_sync: bool,
    pub pending_focus_editor: bool,
    pub pending_blur_editor: bool,
    pub pending_sync_editor_content: bool,
    pub pending_sync_editor_style: bool,
    pub pending_copy_to_pasteboard: bool,
    pub pending_paste_new_note: bool,
    pub pending_toggle_checklist: bool,
    pub pending_sound: Option<SoundCue>,

    last_tick: Instant,
}

impl AppState {
    pub fn new() -> Self {
        let db = Database::open_default()
            .or_else(|_| Database::open_in_memory())
            .expect("SQLite init");
        Self::with_db(db)
    }

    pub fn new_preview() -> Self {
        let db = Database::open_in_memory().expect("in-memory SQLite");
        let mut st = Self::with_db(db);
        st.render_text_in_canvas = true;
        st
    }

    pub fn with_db(db: Database) -> Self {
        let mut config = AppConfig::load(&db);
        let mut notes = db.load_notes().unwrap_or_default();

        if notes.is_empty() {
            let note = db
                .create_note("", config.default_color.as_str())
                .expect("create initial sticky note");
            notes.push(note);
        }

        let active_note_id = config
            .active_note_id
            .filter(|id| notes.iter().any(|n| n.id == *id))
            .unwrap_or(notes[0].id);
        config.active_note_id = Some(active_note_id);

        Self {
            db,
            config,
            notes,
            active_note_id,
            editing: false,
            copy_flash_secs: 0.0,
            render_text_in_canvas: false,
            click_through: false,
            pre_click_through_opacity: None,
            stack_scroll: 0,
            is_hovered: false,
            hover_alpha: 0.0,
            cursor_x: -1.0,
            cursor_y: -1.0,
            hit_targets: Vec::with_capacity(48),
            pending_show: false,
            pending_hide: false,
            pending_resize: false,
            pending_click_through_sync: false,
            pending_focus_editor: false,
            pending_blur_editor: false,
            pending_sync_editor_content: true,
            pending_sync_editor_style: true,
            pending_copy_to_pasteboard: false,
            pending_paste_new_note: false,
            pending_toggle_checklist: false,
            pending_sound: None,
            last_tick: Instant::now(),
        }
    }

    pub fn reload_notes(&mut self) {
        self.notes = self.db.load_notes().unwrap_or_default();
        if self.notes.is_empty() {
            if let Ok(n) = self
                .db
                .create_note("", self.config.default_color.as_str())
            {
                self.notes.push(n);
            }
        }
        if !self.notes.iter().any(|n| n.id == self.active_note_id) {
            self.active_note_id = self.notes[0].id;
            self.config.active_note_id = Some(self.active_note_id);
        }
        let max_rows = self.notes.len().div_ceil(2).saturating_sub(1);
        if self.stack_scroll > max_rows {
            self.stack_scroll = max_rows;
        }
    }

    pub fn active_note(&self) -> &StickyNote {
        self.notes
            .iter()
            .find(|n| n.id == self.active_note_id)
            .unwrap_or(&self.notes[0])
    }

    pub fn active_note_index(&self) -> usize {
        self.notes
            .iter()
            .position(|n| n.id == self.active_note_id)
            .unwrap_or(0)
    }

    pub fn active_paper_color(&self) -> PaperColor {
        PaperColor::from_str(&self.active_note().color)
    }

    /// Saves live text edits from the embedded NSTextView straight into SQLite WAL.
    pub fn update_active_note_text(&mut self, text: &str) {
        let id = self.active_note_id;
        if let Some(note) = self.notes.iter_mut().find(|n| n.id == id) {
            if note.content == text {
                return;
            }
            note.content = text.to_string();
            if let Ok(ts) = self.db.update_note_content(id, text) {
                note.updated_at = ts;
            }
        }
    }

    /// Creates a new note pre-populated with pasted clipboard content.
    pub fn create_note_with_content(&mut self, content: &str) {
        let color = self.config.default_color;
        if let Ok(note) = self.db.create_note(content, color.as_str()) {
            self.active_note_id = note.id;
            self.config.active_note_id = Some(note.id);
            self.config.view_mode = ViewMode::Note;
            if self.config.size_preset.is_pill() {
                self.config.size_preset = self.config.last_expanded_size;
                self.pending_resize = true;
            }
            self.reload_notes();
            self.pending_show = true;
            self.pending_sync_editor_content = true;
            self.pending_sync_editor_style = true;
            self.pending_focus_editor = true;
            self.pending_sound = Some(SoundCue::Add);
            self.save_config();
        }
    }

    pub fn save_config(&self) {
        self.config.save(&self.db);
    }

    /// Returns true if a visual repaint is actually needed (so idle CPU stays ~0%).
    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let elapsed = now.saturating_duration_since(self.last_tick);
        let dt_ms = elapsed.as_millis() as u64;
        self.last_tick += Duration::from_millis(dt_ms);
        let dt_sec = (dt_ms.min(500) as f64) / 1000.0;

        let mut dirty = false;

        let target_alpha = if self.is_hovered { 1.0 } else { 0.0 };
        if (self.hover_alpha - target_alpha).abs() > 0.002 {
            let speed = if target_alpha > self.hover_alpha {
                10.0
            } else {
                6.0
            };
            self.hover_alpha += (target_alpha - self.hover_alpha) * (dt_sec * speed).min(1.0);
            if (self.hover_alpha - target_alpha).abs() < 0.006 {
                self.hover_alpha = target_alpha;
            }
            dirty = true;
        }

        if self.copy_flash_secs > 0.0 {
            self.copy_flash_secs = (self.copy_flash_secs - dt_sec).max(0.0);
            dirty = true;
        }

        dirty
    }

    pub fn apply_action(&mut self, action: Action) {
        let mut save = true;
        match action {
            Action::SetView(v) => {
                self.config.view_mode = v;
                if v == ViewMode::Stack {
                    self.editing = false;
                    self.pending_blur_editor = true;
                } else {
                    self.pending_sync_editor_content = true;
                }
                self.pending_sync_editor_style = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::NewNote => {
                if self.click_through {
                    self.click_through = false;
                    if let Some(prev) = self.pre_click_through_opacity.take() {
                        self.config.opacity = prev;
                    }
                    self.pending_click_through_sync = true;
                }
                if self.config.size_preset.is_pill() {
                    self.config.size_preset = self.config.last_expanded_size;
                    self.pending_resize = true;
                }
                let active_is_blank = self.active_note().content.trim().is_empty();
                if active_is_blank {
                    self.config.view_mode = ViewMode::Note;
                    self.pending_show = true;
                    self.pending_sync_editor_content = true;
                    self.pending_sync_editor_style = true;
                    self.pending_focus_editor = true;
                    self.pending_sound = Some(SoundCue::Tap);
                } else if let Ok(note) = self
                    .db
                    .create_note("", self.config.default_color.as_str())
                {
                    self.active_note_id = note.id;
                    self.config.active_note_id = Some(note.id);
                    self.config.view_mode = ViewMode::Note;
                    self.reload_notes();
                    self.pending_show = true;
                    self.pending_sync_editor_content = true;
                    self.pending_sync_editor_style = true;
                    self.pending_focus_editor = true;
                    self.pending_sound = Some(SoundCue::Add);
                }
            }
            Action::SelectNote(id) => {
                if self.notes.iter().any(|n| n.id == id) {
                    self.active_note_id = id;
                    self.config.active_note_id = Some(id);
                    self.config.view_mode = ViewMode::Note;
                    self.pending_sync_editor_content = true;
                    self.pending_sync_editor_style = true;
                    self.pending_sound = Some(SoundCue::Flip);
                }
            }
            Action::DeleteNote(id) => {
                let _ = self.db.delete_note(id);
                self.reload_notes();
                self.config.active_note_id = Some(self.active_note_id);
                self.pending_sync_editor_content = true;
                self.pending_sync_editor_style = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::NextNote => {
                if self.notes.len() > 1 {
                    let idx = (self.active_note_index() + 1) % self.notes.len();
                    self.active_note_id = self.notes[idx].id;
                    self.config.active_note_id = Some(self.active_note_id);
                    self.config.view_mode = ViewMode::Note;
                    self.pending_sync_editor_content = true;
                    self.pending_sync_editor_style = true;
                    self.pending_sound = Some(SoundCue::Flip);
                } else {
                    self.pending_sound = Some(SoundCue::Tap);
                }
            }
            Action::PrevNote => {
                if self.notes.len() > 1 {
                    let len = self.notes.len();
                    let idx = (self.active_note_index() + len - 1) % len;
                    self.active_note_id = self.notes[idx].id;
                    self.config.active_note_id = Some(self.active_note_id);
                    self.config.view_mode = ViewMode::Note;
                    self.pending_sync_editor_content = true;
                    self.pending_sync_editor_style = true;
                    self.pending_sound = Some(SoundCue::Flip);
                } else {
                    self.pending_sound = Some(SoundCue::Tap);
                }
            }
            Action::FocusEditor => {
                if self.config.view_mode == ViewMode::Note && !self.config.size_preset.is_pill() {
                    self.editing = true;
                    self.pending_focus_editor = true;
                }
                save = false;
            }
            Action::BlurEditor => {
                self.editing = false;
                self.pending_blur_editor = true;
                save = false;
            }
            Action::CopyActiveNote => {
                self.pending_copy_to_pasteboard = true;
                self.copy_flash_secs = 1.4;
                self.pending_sound = Some(SoundCue::Copy);
                save = false;
            }
            Action::PasteAsNewNote => {
                self.pending_paste_new_note = true;
                save = false;
            }
            Action::ToggleChecklist => {
                if self.config.view_mode == ViewMode::Note && !self.config.size_preset.is_pill() {
                    self.pending_toggle_checklist = true;
                    self.pending_sound = Some(SoundCue::Tap);
                }
                save = false;
            }
            Action::ToggleNightMode => {
                self.config.night_mode = !self.config.night_mode;
                self.pending_sync_editor_style = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::CycleColor => {
                if self.config.night_mode {
                    self.config.night_mode = false;
                } else {
                    let next = self.active_paper_color().next();
                    self.config.default_color = next;
                    let id = self.active_note_id;
                    let _ = self.db.update_note_color(id, next.as_str());
                    if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) {
                        n.color = next.as_str().to_string();
                    }
                }
                self.pending_sync_editor_style = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::CycleHandwriting => {
                self.config.handwriting = self.config.handwriting.next();
                self.pending_sync_editor_style = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::SetHandwriting(style) => {
                self.config.handwriting = style;
                self.pending_sync_editor_style = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::IncreaseFontSize => {
                self.config.font_size =
                    (self.config.font_size + FONT_SIZE_STEP).min(MAX_FONT_SIZE);
                self.pending_sync_editor_style = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::DecreaseFontSize => {
                self.config.font_size =
                    (self.config.font_size - FONT_SIZE_STEP).max(MIN_FONT_SIZE);
                self.pending_sync_editor_style = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::ResetFontSize => {
                self.config.font_size = DEFAULT_FONT_SIZE;
                self.pending_sync_editor_style = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::CycleOpacity => {
                self.config.opacity = if self.config.opacity > 0.90 {
                    0.86
                } else if self.config.opacity > 0.68 {
                    0.56
                } else if self.config.opacity > 0.34 {
                    0.22
                } else {
                    0.96
                };
                self.pending_sync_editor_style = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::ToggleClickThrough => {
                self.click_through = !self.click_through;
                if self.click_through {
                    self.pre_click_through_opacity = Some(self.config.opacity);
                    self.config.opacity = 0.22;
                    self.editing = false;
                    self.is_hovered = false;
                    self.pending_blur_editor = true;
                } else if let Some(prev) = self.pre_click_through_opacity.take() {
                    self.config.opacity = prev;
                }
                self.pending_click_through_sync = true;
                self.pending_sync_editor_style = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::ToggleSound => {
                self.config.sound_enabled = !self.config.sound_enabled;
                if self.config.sound_enabled {
                    self.pending_sound = Some(SoundCue::Tap);
                }
            }
            Action::CycleSize => {
                if self.config.size_preset.is_pill() {
                    self.config.size_preset = self.config.last_expanded_size;
                    self.pending_sync_editor_content = true;
                } else {
                    self.config.size_preset = self.config.size_preset.next_square();
                    self.config.last_expanded_size = self.config.size_preset;
                }
                self.pending_resize = true;
                self.pending_sync_editor_style = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::TogglePill => {
                if self.config.size_preset.is_pill() {
                    self.config.size_preset = self.config.last_expanded_size;
                    self.pending_sync_editor_content = true;
                } else {
                    self.config.last_expanded_size = self.config.size_preset;
                    self.config.size_preset = SizePreset::Pill;
                    self.editing = false;
                    self.pending_blur_editor = true;
                }
                self.pending_resize = true;
                self.pending_show = true;
                self.pending_sync_editor_style = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::SetSize(preset) => {
                if !preset.is_pill() {
                    self.config.last_expanded_size = preset;
                } else {
                    self.editing = false;
                    self.pending_blur_editor = true;
                }
                self.config.size_preset = preset;
                self.pending_resize = true;
                self.pending_sync_editor_style = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::HideWindow => {
                self.editing = false;
                self.pending_blur_editor = true;
                self.pending_hide = true;
                save = false;
            }
        }
        if save {
            self.save_config();
        }
    }

    pub fn hit_test(&self, x: f64, y: f64, secondary: bool) -> Option<Action> {
        for t in self.hit_targets.iter().rev() {
            if t.rect.contains(x, y) {
                if secondary {
                    return t.secondary_action.or(Some(t.action));
                }
                return Some(t.action);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_color_is_exact_standby_gold_and_cycles_all_seven() {
        let mut c = PaperColor::Gold;
        let (r, g, b) = c.rgb();
        assert_eq!((r * 255.0).round() as u8, 198);
        assert_eq!((g * 255.0).round() as u8, 154);
        assert_eq!((b * 255.0).round() as u8, 52);

        for _ in 0..7 {
            c = c.next();
        }
        assert_eq!(c, PaperColor::Gold);
    }

    #[test]
    fn size_presets_are_compact_sticky_squares_and_mini_pill() {
        assert_eq!(SizePreset::Pill.dimensions(), (260.0, 44.0));
        assert_eq!(SizePreset::Compact.dimensions(), (228.0, 228.0));
        assert_eq!(SizePreset::Standard.dimensions(), (268.0, 268.0));
        assert_eq!(SizePreset::Large.dimensions(), (324.0, 324.0));
    }

    #[test]
    fn cycle_size_only_cycles_squares_and_toggle_pill_restores_exact_size() {
        let mut st = AppState::new_preview();
        assert_eq!(st.config.size_preset, SizePreset::Standard);

        // Resize button cycles strictly Standard -> Large -> Compact -> Standard (never Pill!)
        st.apply_action(Action::CycleSize);
        assert_eq!(st.config.size_preset, SizePreset::Large);
        st.apply_action(Action::CycleSize);
        assert_eq!(st.config.size_preset, SizePreset::Compact);
        st.apply_action(Action::CycleSize);
        assert_eq!(st.config.size_preset, SizePreset::Standard);

        // Mini Pill button toggles Pill <-> exact previous square size
        st.apply_action(Action::CycleSize); // Large
        assert_eq!(st.config.size_preset, SizePreset::Large);
        st.apply_action(Action::TogglePill);
        assert_eq!(st.config.size_preset, SizePreset::Pill);
        st.apply_action(Action::TogglePill);
        assert_eq!(st.config.size_preset, SizePreset::Large);

        // Switching to Stack view must always trigger editor visibility sync
        st.pending_sync_editor_style = false;
        st.apply_action(Action::SetView(ViewMode::Stack));
        assert!(st.pending_sync_editor_style);
        assert!(st.pending_blur_editor);
    }

    #[test]
    fn handwriting_cycles_and_font_size_clamps_cleanly() {
        let mut st = AppState::new_preview();
        assert_eq!(st.config.handwriting, HandwritingStyle::Noteworthy);
        assert_eq!(st.config.font_size, DEFAULT_FONT_SIZE);

        for _ in 0..6 {
            st.apply_action(Action::CycleHandwriting);
        }
        assert_eq!(st.config.handwriting, HandwritingStyle::Noteworthy);

        for _ in 0..20 {
            st.apply_action(Action::IncreaseFontSize);
        }
        assert_eq!(st.config.font_size, MAX_FONT_SIZE);

        for _ in 0..30 {
            st.apply_action(Action::DecreaseFontSize);
        }
        assert_eq!(st.config.font_size, MIN_FONT_SIZE);

        st.apply_action(Action::ResetFontSize);
        assert_eq!(st.config.font_size, DEFAULT_FONT_SIZE);
    }

    #[test]
    fn notes_lifecycle_color_cycling_and_deletion() {
        let mut st = AppState::new_preview();
        assert_eq!(st.notes.len(), 1);
        assert_eq!(st.active_paper_color(), PaperColor::Gold);

        st.update_active_note_text("First sticky note\nLine two");
        assert_eq!(st.active_note().content, "First sticky note\nLine two");

        st.apply_action(Action::CycleColor);
        assert_eq!(st.active_paper_color(), PaperColor::White);
        assert_eq!(st.config.default_color, PaperColor::White);

        st.apply_action(Action::NewNote);
        assert_eq!(st.notes.len(), 2);
        assert_eq!(st.active_note().content, "");
        assert_eq!(st.active_paper_color(), PaperColor::White);

        let id_to_delete = st.active_note_id;
        st.apply_action(Action::DeleteNote(id_to_delete));
        assert_eq!(st.notes.len(), 1);
        assert_eq!(st.active_note().content, "First sticky note\nLine two");

        let last_id = st.active_note_id;
        st.apply_action(Action::DeleteNote(last_id));
        assert_eq!(st.notes.len(), 1);
        assert_eq!(st.active_note().content, "");
    }
}
