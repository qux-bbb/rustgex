use crate::doc::Document;
use crate::raster;
use crate::theme::*;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rustgex_core::{
    Analysis, Category, CheatSection, Flags, Flavor, Language, PatternStep, analyze_language,
    build_diagram_highlighted, cheatsheet, describe_language, generate_snippet_language,
    pattern_step, sample_by_id, samples,
};
use std::sync::Arc;
use std::time::Duration;

gpui_kit::actions!(
    rustgex,
    [
        OpenCheatsheet,
        OpenLibrary,
        SaveDocument,
        OpenDocument,
        OpenLink,
        CopySnippet
    ]
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Overlay {
    None,
    Library,
    Cheatsheet,
    Code,
    Share,
    OpenLink,
    Shortcuts,
    Details,
    About,
}

#[derive(Clone)]
struct PreviewRun {
    text: String,
    bg: Option<u32>,
    fg: u32,
}

/// Drag payloads for the two independent handles on the test-string slider.
#[derive(Clone, Copy)]
struct StartDrag;
#[derive(Clone, Copy)]
struct StepDrag;

/// GPUI renders a tiny view under the pointer for an active drag. Our handles
/// redraw themselves from the slider value, so the ghost stays transparent.
struct SliderGhost;

impl Render for SliderGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size(px(0.))
    }
}

pub struct RustgexApp {
    focus: FocusHandle,
    regex_input: Entity<TextareaState>,
    test_input: Entity<TextareaState>,
    library_search: Entity<InputState>,
    link_input: Entity<InputState>,
    title_input: Entity<InputState>,
    desc_input: Entity<InputState>,
    title: String,
    description: String,
    pattern: String,
    test_text: String,
    flavor: Flavor,
    flags: Flags,
    language: Language,
    sample_id: Option<String>,
    start_at: usize,
    /// The topmost `POSITION` (Step) knob. Mirrors Debuggex's step cursor: it
    /// advances along the test string without changing `start_at` or the match
    /// result; a magenta range from START to POSITION shows its progress.
    step: usize,
    /// True while `load_document` programmatically replaces the test editor's
    /// text: `set_value` resets the editor caret to 0, which must not overwrite
    /// the restored/clamped position while the document is being installed.
    suppress_test_cursor_sync: bool,
    /// Byte offsets of all active regex atoms for the POSITION progress
    /// markers drawn over the pattern editor, plus the end offset at accept.
    /// Empty means the partial NFA has no active state, so no line is painted.
    regex_markers: Vec<usize>,
    /// Active atoms/accepting flag from the same partial NFA, used to draw
    /// magenta state markers inside the railroad diagram.
    step_state: PatternStep,
    overlay: Overlay,
    visual_mode: bool,
    zoom: Option<f32>,
    flavor_menu: bool,
    flags_menu: bool,
    library_query: String,
    link_error: Option<String>,
    library_category: Option<Category>,
    analysis: Analysis,
    diagram_image: Option<Arc<RenderImage>>,
    toast: Option<String>,
    toast_serial: u64,
    _subscriptions: Vec<Subscription>,
}

fn h(hex: u32) -> Rgba {
    rgb(hex)
}

fn capture_color(index: usize) -> (u32, u32) {
    let slot = index.saturating_sub(1) % CAPTURE_BG.len();
    (CAPTURE_BG[slot], CAPTURE_FG[slot])
}

const SENTINEL_TITLE_EN: &str = "Untitled Regex";
const SENTINEL_TITLE_ZH: &str = "未命名正则";
const SENTINEL_DESC_EN: &str = "No description";
const SENTINEL_DESC_ZH: &str = "暂无说明";

fn localize_sentinel_title(title: String, language: Language) -> String {
    if title == SENTINEL_TITLE_EN || title == SENTINEL_TITLE_ZH {
        language
            .text(SENTINEL_TITLE_EN, SENTINEL_TITLE_ZH)
            .to_string()
    } else {
        title
    }
}

fn localize_sentinel_description(description: String, language: Language) -> String {
    if description == SENTINEL_DESC_EN || description == SENTINEL_DESC_ZH {
        language
            .text(SENTINEL_DESC_EN, SENTINEL_DESC_ZH)
            .to_string()
    } else {
        description
    }
}

/// Recognize documents that came from the bundled library, including older
/// files that did not store `sample_id`. Custom titles never get overwritten.
fn detect_sample(doc: &Document) -> Option<rustgex_core::Sample> {
    if let Some(id) = doc.sample_id.as_deref()
        && let Some(sample) = sample_by_id(id)
        && sample.pattern == doc.pattern
        && sample.flavor == doc.flavor
    {
        return Some(sample);
    }
    samples().into_iter().find(|sample| {
        sample.pattern == doc.pattern
            && sample.flavor == doc.flavor
            && (doc.title == sample.title || doc.title == sample.title_zh)
            && (doc.description == sample.description || doc.description == sample.description_zh)
    })
}

fn sample_matches_query(
    sample: &rustgex_core::Sample,
    query: &str,
    active_category: Option<Category>,
) -> bool {
    if active_category.is_some_and(|category| sample.category != category) {
        return false;
    }
    if query.is_empty() {
        return true;
    }
    let haystacks = [
        sample.title,
        sample.title_zh,
        sample.description,
        sample.description_zh,
        sample.pattern,
        sample.flavor.name(),
        sample.category.name(),
        sample.category.localized_name(Language::Chinese),
    ];
    haystacks
        .iter()
        .any(|text| text.to_lowercase().contains(query))
}

/// Horizontal inset that keeps the full 46px POSITION handle inside the track
/// hitbox at the first and last character positions.
const SLIDER_INSET: f32 = 24.0;

/// Map a pointer position on the test-string slider to a character index.
fn slider_value_at(pointer_x: f32, track_origin_x: f32, track_width: f32, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    let usable = (track_width - SLIDER_INSET * 2.0).max(1.0);
    let x = (pointer_x - track_origin_x - SLIDER_INSET).clamp(0.0, usable);
    ((x / usable) * count as f32)
        .round()
        .clamp(0.0, count as f32) as usize
}

impl RustgexApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, initial: Document) -> Self {
        let doc = initial.sanitize();
        // START and POSITION are transient view state on Debuggex: a fresh
        // load of the page, a shared link or a saved state always opens with
        // both handles at zero. Ignore any legacy `start_at` in the input.
        let start_at = 0;
        let pattern = doc.pattern.clone();
        let test_text = doc.test.clone();
        let flavor = doc.flavor;
        let flags = doc.flags;
        let language = doc.language.unwrap_or_default();
        let sample = detect_sample(&doc);
        let sample_id = sample.as_ref().map(|s| s.id.to_string());
        let title = if let Some(s) = &sample {
            s.localized_title(language).to_string()
        } else {
            localize_sentinel_title(doc.title.clone(), language)
        };
        let description = if let Some(s) = &sample {
            s.localized_description(language).to_string()
        } else {
            localize_sentinel_description(doc.description.clone(), language)
        };

        let regex_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .default_value(doc.pattern.clone())
                .rows(2)
                .placeholder(language.text("My regular expression", "我的正则表达式"))
        });
        let test_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .default_value(doc.test.clone())
                .rows(2)
                .placeholder(language.text("My test data", "我的测试数据"))
        });
        let library_search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(language.text("Search the pattern library…", "搜索示例库…"))
        });
        let title_input = cx.new(|cx| InputState::new(window, cx).default_value(title.clone()));
        let desc_input =
            cx.new(|cx| InputState::new(window, cx).default_value(description.clone()));
        let link_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(language.text(
                "Paste rustgex://open?d=… or the whole command…",
                "粘贴 rustgex://open?d=… 或对方发来的整条命令…",
            ))
        });

        let mut subscriptions = Vec::new();
        subscriptions.push(cx.subscribe_in(
            &regex_input,
            window,
            |this: &mut Self, state: &Entity<TextareaState>, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.pattern = state.read(cx).value().to_string();
                    this.sample_id = None;
                    this.recompute(cx);
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &test_input,
            window,
            |this: &mut Self, state: &Entity<TextareaState>, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.test_text = state.read(cx).value().to_string();
                    let n = this.test_text.chars().count();
                    if this.start_at > n {
                        this.start_at = n;
                    }
                    // Typing in the Result editor leaves the editor caret at
                    // the edit point, and Debuggex's POSITION follows it.
                    this.sync_step_from_test_cursor(cx);
                    if this.step > n {
                        this.step = n;
                    }
                    this.recompute(cx);
                }
            },
        ));
        // Debuggex listens to the Ace editor's `changeCursor` and copies the
        // caret's character index into the Step model. GPUI inputs do not emit
        // an InputEvent for caret movement, but they notify their entity; an
        // observer gives us the same hook for clicks, arrows and selections.
        subscriptions.push(cx.observe_in(
            &test_input,
            window,
            |this: &mut Self, _state: Entity<TextareaState>, _window, cx| {
                if !this.suppress_test_cursor_sync {
                    let before = this.step;
                    this.sync_step_from_test_cursor(cx);
                    if this.step != before {
                        this.sync_regex_marker(cx);
                        this.rebuild_highlighted_diagram();
                        cx.notify();
                    }
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &library_search,
            window,
            |this: &mut Self, state: &Entity<InputState>, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.library_query = state.read(cx).value().to_string();
                    cx.notify();
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &link_input,
            window,
            |this: &mut Self, state: &Entity<InputState>, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.link_error = None;
                    cx.notify();
                } else if matches!(event, InputEvent::PressEnter { .. }) {
                    let text = state.read(cx).value().to_string();
                    this.open_shared_link_text(&text, window, cx);
                }
            },
        ));

        let focus = cx.focus_handle();
        let analysis = analyze_language(&pattern, flavor, flags, &test_text, start_at, language);

        let mut app = Self {
            focus,
            regex_input,
            test_input,
            library_search,
            link_input,
            title_input,
            desc_input,
            title,
            description,
            pattern,
            test_text,
            flavor,
            flags,
            language,
            sample_id,
            start_at,
            step: 0,
            suppress_test_cursor_sync: false,
            regex_markers: Vec::new(),
            step_state: PatternStep::default(),
            overlay: Overlay::None,
            visual_mode: true,
            zoom: None,
            flavor_menu: false,
            flags_menu: false,
            library_query: String::new(),
            link_error: None,
            library_category: None,
            analysis,
            diagram_image: None,
            toast: None,
            toast_serial: 0,
            _subscriptions: subscriptions,
        };
        app.sync_result_highlights(cx);
        app.sync_regex_marker(cx);
        app.rebuild_highlighted_diagram();
        window.focus(&app.focus, cx);
        app.start_cursor_follow(window, cx);
        app
    }

    fn document(&self) -> Document {
        Document {
            version: 1,
            title: self.title.clone(),
            description: self.description.clone(),
            pattern: self.pattern.clone(),
            test: self.test_text.clone(),
            flavor: self.flavor,
            flags: self.flags,
            // Not serialized anymore; kept zeroed for semantic clarity.
            start_at: 0,
            language: Some(self.language),
            sample_id: self.sample_id.clone(),
        }
        .sanitize()
    }

    fn recompute(&mut self, cx: &mut Context<Self>) {
        let count = self.test_text.chars().count();
        self.start_at = self.start_at.min(count);
        self.step = self.step.min(count);
        self.analysis = analyze_language(
            &self.pattern,
            self.flavor,
            self.flags,
            &self.test_text,
            self.start_at,
            self.language,
        );
        self.sync_result_highlights(cx);
        self.sync_regex_marker(cx);
        self.rebuild_highlighted_diagram();
        self.document().save_session();
        cx.notify();
    }

    /// Copy the Result editor's UTF-8 byte caret into the character-indexed
    /// POSITION model without stealing focus from the editor.
    fn sync_step_from_test_cursor(&mut self, cx: &mut Context<Self>) {
        let input = self.test_input.read(cx);
        let value = input.value();
        let byte = input.cursor();
        let step = value
            .get(..byte)
            .map(|prefix| prefix.chars().count())
            .unwrap_or_else(|| value.chars().count());
        self.step = step.min(value.chars().count());
    }

    /// Recompute the partial-NFA state for the current START/POSITION. Besides
    /// feeding the regex editor's source-offset marker, it returns all active
    /// source atoms and the accepting flag for the railroad diagram.
    fn sync_regex_marker(&mut self, _cx: &mut Context<Self>) {
        let state = self
            .analysis
            .ast
            .as_ref()
            .map(|ast| {
                pattern_step(
                    &self.pattern,
                    ast,
                    &self.test_text,
                    self.start_at,
                    self.step,
                    self.flags,
                )
            })
            .unwrap_or_default();
        self.regex_markers = state
            .markers
            .iter()
            .map(|offset| (*offset).min(self.pattern.len()))
            .collect();
        self.regex_markers.sort_unstable();
        self.regex_markers.dedup();
        self.step_state = state;
    }

    /// Move the Result caret to POSITION and keep the test editor focused.
    /// Debuggex's POSITION knob behaves like a caret scrubber: dragging it
    /// walks the editor cursor through the test string while the NFA markers
    /// follow. The 35 ms cursor poll then reads the same offset we just set,
    /// so it cannot snap the knob back to the caret's old position.
    fn sync_test_cursor_to_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let byte = self
            .test_text
            .char_indices()
            .nth(self.step)
            .map(|(index, _)| index)
            .unwrap_or(self.test_text.len());
        self.test_input.update(cx, |input, cx| {
            input.set_selected_range(byte..byte, cx);
            input.focus(window, cx);
        });
    }

    /// Paint the Result editor's two Debuggex markers: a grey `[0, START)`
    /// marker plus every non-empty global match in warm yellow. Both are text
    /// decorations, not editor selections, so they never move the caret or
    /// interfere with typing, cursor following or POSITION. The separate
    /// preview strip and capture legend remain as the richer breakdown.
    fn sync_result_highlights(&mut self, cx: &mut Context<Self>) {
        const LIMIT: usize = 1200;
        let byte_offsets: Vec<usize> = self
            .test_text
            .char_indices()
            .map(|(index, _)| index)
            .chain(std::iter::once(self.test_text.len()))
            .collect();
        let style = HighlightStyle {
            background_color: Some(h(0xffeb99).into()),
            ..Default::default()
        };
        let prefix_style = HighlightStyle {
            background_color: Some(h(SELECTION).into()),
            ..Default::default()
        };
        let mut decorations: Vec<gpui_kit::base::input::TextDecoration> = Vec::new();
        if let Some(prefix_end) = byte_offsets.get(self.start_at)
            && *prefix_end > 0
        {
            decorations.push(gpui_kit::base::input::TextDecoration::new(
                0..*prefix_end,
                prefix_style,
            ));
        }
        decorations.extend(
            self.analysis
                .all_matches
                .iter()
                .filter(|matched| matched.end > matched.start)
                .take(LIMIT)
                .filter_map(|matched| {
                    let start = *byte_offsets.get(matched.start)?;
                    let end = *byte_offsets.get(matched.end)?;
                    (start < end)
                        .then(|| gpui_kit::base::input::TextDecoration::new(start..end, style))
                }),
        );
        self.test_input
            .update(cx, |input, cx| input.set_decorations(decorations, cx));
    }

    /// Rebuild the railroad diagram with Debuggex-style magenta ticks through
    /// active atoms (and a magenta accept circle when matching has completed).
    fn rebuild_highlighted_diagram(&mut self) {
        self.diagram_image = self.analysis.ast.as_ref().and_then(|ast| {
            let diagram = build_diagram_highlighted(
                ast,
                self.language,
                &self.step_state.atoms,
                self.step_state.accept,
            );
            raster::rasterize(&diagram.svg, diagram.width, diagram.height, 2.5).ok()
        });
    }

    /// GPUI text areas do not emit an event for caret-only moves. Poll the
    /// caret on a short UI timer (Debuggex's Ace cursor listener is push-based,
    /// this is the equivalent pull) so clicks, arrow keys and mouse drags all
    /// keep POSITION and the regex progress marker in sync.
    fn start_cursor_follow(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(35))
                    .await;
                let alive = this
                    .update(cx, |this, cx| {
                        if this.suppress_test_cursor_sync {
                            return;
                        }
                        let before = this.step;
                        this.sync_step_from_test_cursor(cx);
                        if this.step != before {
                            this.sync_regex_marker(cx);
                            this.rebuild_highlighted_diagram();
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
            Ok::<(), anyhow::Error>(())
        })
        .detach();
    }

    fn set_language(&mut self, language: Language, window: &mut Window, cx: &mut Context<Self>) {
        if self.language == language {
            return;
        }
        self.language = language;
        if let Some(sample) = self.sample_id.as_deref().and_then(sample_by_id) {
            self.title = sample.localized_title(language).to_string();
            self.description = sample.localized_description(language).to_string();
        } else {
            self.title = localize_sentinel_title(std::mem::take(&mut self.title), language);
            self.description =
                localize_sentinel_description(std::mem::take(&mut self.description), language);
        }
        let title = self.title.clone();
        let description = self.description.clone();
        self.title_input
            .update(cx, |input, cx| input.set_value(title, window, cx));
        self.desc_input
            .update(cx, |input, cx| input.set_value(description, window, cx));
        let regex_placeholder = language.text("My regular expression", "我的正则表达式");
        let test_placeholder = language.text("My test data", "我的测试数据");
        let search_placeholder = language.text("Search the pattern library…", "搜索示例库…");
        self.regex_input.update(cx, |input, cx| {
            input.set_placeholder(regex_placeholder, window, cx)
        });
        self.test_input.update(cx, |input, cx| {
            input.set_placeholder(test_placeholder, window, cx)
        });
        self.library_search.update(cx, |input, cx| {
            input.set_placeholder(search_placeholder, window, cx)
        });
        window.set_window_title(language.text(
            "Debuggex — Visual Regex Tester",
            "Debuggex — 可视化正则测试器",
        ));
        self.recompute(cx);
        self.show_toast(
            language.text("Interface language: English", "界面语言：简体中文"),
            window,
            cx,
        );
    }

    fn show_toast(&mut self, text: impl Into<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.toast_serial += 1;
        let serial = self.toast_serial;
        self.toast = Some(text.into());
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let _ = this.update(cx, |this, cx| {
                if this.toast_serial == serial {
                    this.toast = None;
                    cx.notify();
                }
            });
            Ok::<(), anyhow::Error>(())
        })
        .detach();
    }

    fn copy(
        &mut self,
        text: impl Into<String>,
        message: impl Into<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.into()));
        self.show_toast(message, window, cx);
    }

    /// Decode a link the user pasted (or read from the clipboard) and load it
    /// as a fresh document. Invalid input stays in the dialog so it can be
    /// corrected; `Document::from_share_link` also extracts the URL from an
    /// old-style `rustgex --open "…"` command or surrounding chat text.
    fn open_shared_link_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if text.trim().is_empty() {
            self.link_error = Some(
                self.language
                    .text("Paste a share link first.", "请先粘贴分享链接。")
                    .to_string(),
            );
            cx.notify();
            return;
        }
        match Document::from_share_link(text) {
            Ok(doc) => {
                let message = self.language.text("Opened shared link", "已打开分享链接");
                self.load_document(window, cx, doc, false);
                self.show_toast(message, window, cx);
            }
            Err(err) => {
                self.link_error = Some(self.language.choose(
                    format!("Could not open link: {err}"),
                    format!("无法打开链接：{err}"),
                ));
                cx.notify();
            }
        }
    }

    fn load_document(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        doc: Document,
        keep_position: bool,
    ) {
        let doc = doc.sanitize();
        let sample = detect_sample(&doc);
        let sample_id = sample.as_ref().map(|s| s.id.to_string());
        self.title = if let Some(s) = &sample {
            s.localized_title(self.language).to_string()
        } else {
            localize_sentinel_title(doc.title.clone(), self.language)
        };
        self.description = if let Some(s) = &sample {
            s.localized_description(self.language).to_string()
        } else {
            localize_sentinel_description(doc.description.clone(), self.language)
        };
        self.sample_id = sample_id;
        self.pattern = doc.pattern.clone();
        self.test_text = doc.test.clone();
        self.flavor = doc.flavor;
        self.flags = doc.flags;
        let count = doc.test.chars().count();
        if keep_position {
            // Debuggex's setExample only swaps the expression/test string and
            // lets its watcher clamp the two handles to the new text length.
            self.start_at = self.start_at.min(count);
            self.step = self.step.min(count);
        } else {
            // Opening a saved document/share link is a fresh view state.
            self.start_at = 0;
            self.step = 0;
        }
        self.regex_input.update(cx, |input, cx| {
            input.set_value(doc.pattern.clone(), window, cx)
        });
        let title = self.title.clone();
        let description = self.description.clone();
        self.title_input
            .update(cx, |input, cx| input.set_value(title, window, cx));
        self.desc_input
            .update(cx, |input, cx| input.set_value(description, window, cx));
        self.overlay = Overlay::None;
        self.zoom = None;
        self.flavor_menu = false;
        self.flags_menu = false;
        self.suppress_test_cursor_sync = true;
        let cursor_step = self.step;
        self.test_input.update(cx, |input, cx| {
            input.set_value(doc.test.clone(), window, cx);
            // `set_value` resets the editor caret to 0. Put the caret back at
            // the preserved/clamped POSITION so the cursor poller (and the
            // next real click/arrow key starting point) agrees with it.
            if cursor_step > 0 {
                let byte = doc
                    .test
                    .char_indices()
                    .nth(cursor_step)
                    .map(|(index, _)| index)
                    .unwrap_or(doc.test.len());
                input.set_selected_range(byte..byte, cx);
            }
        });
        // `set_value` resets the textarea caret to 0 in the next effect cycle.
        // Ignore that programmatic notification, then make sure the chosen
        // START/POSITION state wins even if the observer runs in the same
        // flush as this deferred callback.
        let desired_step = self.step;
        self.recompute(cx);
        cx.defer_in(window, move |this, _window, cx| {
            this.suppress_test_cursor_sync = false;
            if this.step != desired_step {
                this.step = desired_step;
                this.sync_regex_marker(cx);
                this.rebuild_highlighted_diagram();
                cx.notify();
            }
        });
    }

    fn apply_sample(
        &mut self,
        sample: &rustgex_core::Sample,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.load_document(window, cx, Document::from_sample(sample), true);
        let title = sample.localized_title(self.language);
        let message = self
            .language
            .choose(format!("Loaded “{title}”"), format!("已加载“{title}”"));
        self.show_toast(message, window, cx);
    }

    fn set_flavor(&mut self, flavor: Flavor, cx: &mut Context<Self>) {
        self.flavor = flavor;
        if flavor == Flavor::JavaScript {
            self.flags.ignore_whitespace = false;
        }
        self.flavor_menu = false;
        self.recompute(cx);
    }

    fn toggle_flag(&mut self, token: &str, cx: &mut Context<Self>) {
        let new_value = !self.flags.is_set(token);
        self.flags.set(token, new_value);
        self.recompute(cx);
    }

    fn export_svg(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lang = self.language;
        let Some(diagram) = &self.analysis.diagram else {
            self.show_toast(
                lang.text(
                    "Nothing to export — fix the pattern first",
                    "没有可导出的内容——请先修正正则",
                ),
                window,
                cx,
            );
            return;
        };
        let default_name = format!("{}.svg", self.document().file_name());
        let svg = diagram.svg.clone();
        let dialog = rfd::AsyncFileDialog::new()
            .set_title(lang.text("Export regex diagram", "导出正则图示"))
            .set_file_name(default_name)
            .add_filter(lang.text("SVG image", "SVG 矢量图"), &["svg"]);
        // Run the native dialog on rfd's worker thread. Opening a blocking
        // dialog inside a GPUI mouse handler keeps the App mutably borrowed
        // while the dialog pumps messages, so the 35 ms cursor poller's
        // `this.update` panics with `RefCell already borrowed`. The async
        // variant returns immediately and delivers the chosen path later.
        cx.spawn_in(window, async move |this, cx| {
            let Some(handle) = dialog.save_file().await else {
                return Ok(());
            };
            let path = handle.path().to_path_buf();
            let message = match std::fs::write(&path, &svg) {
                Ok(_) => lang.choose(
                    format!("Exported SVG → {}", path.display()),
                    format!("已导出 SVG → {}", path.display()),
                ),
                Err(err) => {
                    lang.choose(format!("Export failed: {err}"), format!("导出失败：{err}"))
                }
            };
            let _ = cx.update(|window, app_cx| {
                let _ = this.update(app_cx, |this, cx| {
                    this.show_toast(message, window, cx);
                });
            });
            Ok::<(), anyhow::Error>(())
        })
        .detach();
    }

    fn save_document_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lang = self.language;
        let doc = self.document();
        let name = format!("{}.rustgex", doc.file_name());
        let dialog = rfd::AsyncFileDialog::new()
            .set_title(lang.text("Save regex document", "保存正则文档"))
            .set_file_name(name)
            .add_filter(
                lang.text("rustgex document", "Rustgex 文档"),
                &["rustgex", "json"],
            );
        cx.spawn_in(window, async move |this, cx| {
            let Some(handle) = dialog.save_file().await else {
                return Ok(());
            };
            let path = handle.path().to_path_buf();
            let message = match serde_json::to_string_pretty(&doc)
                .map_err(anyhow::Error::from)
                .and_then(|json| std::fs::write(&path, json).map_err(anyhow::Error::from))
            {
                Ok(_) => lang.choose(
                    format!("Saved → {}", path.display()),
                    format!("已保存 → {}", path.display()),
                ),
                Err(err) => lang.choose(format!("Save failed: {err}"), format!("保存失败：{err}")),
            };
            let _ = cx.update(|window, app_cx| {
                let _ = this.update(app_cx, |this, cx| {
                    this.show_toast(message, window, cx);
                });
            });
            Ok::<(), anyhow::Error>(())
        })
        .detach();
    }

    fn open_document_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lang = self.language;
        let dialog = rfd::AsyncFileDialog::new()
            .set_title(lang.text("Open regex document", "打开正则文档"))
            .add_filter(
                lang.text("rustgex document", "Rustgex 文档"),
                &["rustgex", "json"],
            );
        cx.spawn_in(window, async move |this, cx| {
            let Some(handle) = dialog.pick_file().await else {
                return Ok(());
            };
            let path = handle.path().to_path_buf();
            let loaded = std::fs::read_to_string(&path)
                .map_err(anyhow::Error::from)
                .and_then(|text| {
                    serde_json::from_str::<Document>(&text).map_err(anyhow::Error::from)
                });
            let _ = cx.update(|window, app_cx| {
                let _ = this.update(app_cx, |this, cx| match loaded {
                    Ok(doc) => {
                        this.load_document(window, cx, doc, false);
                        this.show_toast(
                            lang.choose(
                                format!("Opened {}", path.display()),
                                format!("已打开 {}", path.display()),
                            ),
                            window,
                            cx,
                        );
                    }
                    Err(err) => this.show_toast(
                        lang.choose(format!("Open failed: {err}"), format!("打开失败：{err}")),
                        window,
                        cx,
                    ),
                });
            });
            Ok::<(), anyhow::Error>(())
        })
        .detach();
    }

    fn open_overlay(&mut self, overlay: Overlay, window: &mut Window, cx: &mut Context<Self>) {
        self.flavor_menu = false;
        self.flags_menu = false;
        if overlay == Overlay::Details {
            let (title, description) = (self.title.clone(), self.description.clone());
            self.title_input
                .update(cx, |input, cx| input.set_value(title, window, cx));
            self.desc_input
                .update(cx, |input, cx| input.set_value(description, window, cx));
        }
        if overlay == Overlay::Library {
            self.library_query.clear();
            self.library_search
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        if overlay == Overlay::OpenLink {
            self.link_error = None;
            self.link_input.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.focus(window, cx);
            });
        }
        self.overlay = overlay;
        cx.notify();
    }
}

impl Render for RustgexApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = div()
            .id("rustgex-root")
            .track_focus(&self.focus)
            .v_flex()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(h(PAGE))
            .text_color(h(INK))
            .font_family("Segoe UI")
            .text_size(px(13.))
            .child(self.render_header(window, cx))
            .child(self.render_subbar(window, cx))
            .child(self.render_main(window, cx));

        if self.overlay != Overlay::None {
            root = root.child(self.render_overlay(window, cx));
        }
        if let Some(toast) = &self.toast {
            let toast_text = toast.clone();
            root = root.child(
                div()
                    .id("toast-pill")
                    .absolute()
                    .bottom(px(26.))
                    .left(px(0.))
                    .right(px(0.))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .occlude()
                            .max_w(px(780.))
                            .px(px(18.))
                            .py(px(9.))
                            .rounded(px(18.))
                            .bg(h(0x223244))
                            .text_color(h(WHITE))
                            .text_size(px(12.5))
                            .shadow_lg()
                            .child(toast_text),
                    ),
            );
        }
        root.on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
            if event.keystroke.key == "escape" && this.overlay != Overlay::None {
                this.overlay = Overlay::None;
                cx.notify();
            }
        }))
        .on_action(cx.listener(|this, _: &OpenCheatsheet, window, cx| {
            this.open_overlay(Overlay::Cheatsheet, window, cx);
        }))
        .on_action(cx.listener(|this, _: &OpenLibrary, window, cx| {
            this.open_overlay(Overlay::Library, window, cx);
        }))
        .on_action(cx.listener(|this, _: &SaveDocument, window, cx| {
            this.save_document_dialog(window, cx);
        }))
        .on_action(cx.listener(|this, _: &OpenDocument, window, cx| {
            this.open_document_dialog(window, cx);
        }))
        .on_action(cx.listener(|this, _: &OpenLink, window, cx| {
            this.open_overlay(Overlay::OpenLink, window, cx);
        }))
        .on_action(cx.listener(|this, _: &CopySnippet, window, cx| {
            let snippet = self_snippet(this);
            let message = this.language.text("Copied code snippet", "已复制代码片段");
            this.copy(snippet, message, window, cx);
        }))
    }
}

fn self_snippet(app: &RustgexApp) -> String {
    generate_snippet_language(
        &app.pattern,
        app.flavor,
        app.flags,
        &app.test_text,
        app.start_at,
        &app.title,
        app.language,
    )
}

impl RustgexApp {
    fn render_header(&self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.language;
        let nav_item =
            |id: &'static str, label: &'static str, overlay: Overlay, cx: &mut Context<Self>| {
                div()
                    .id(id)
                    .cursor_pointer()
                    .px(px(11.))
                    .h(px(32.))
                    .rounded(px(4.))
                    .flex()
                    .items_center()
                    .text_color(h(NAV_INK))
                    .text_size(px(13.))
                    .hover(|style| style.bg(rgba(0xffffff1a)))
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_overlay(overlay, window, cx);
                    }))
            };
        let language_button = |language: Language, cx: &mut Context<Self>| {
            let active = self.language == language;
            let id = if language == Language::English {
                "lang-option-en"
            } else {
                "lang-option-zh"
            };
            div()
                .id(id)
                .cursor_pointer()
                .h(px(24.))
                .px(px(9.))
                .rounded(px(3.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .when(active, |s| s.bg(h(0xf2f7fb)).text_color(h(BLUE_DARK)))
                .when(!active, |s| {
                    s.text_color(h(0xd7e5f2))
                        .hover(|style| style.bg(rgba(0xffffff1f)).text_color(h(WHITE)))
                })
                .child(language.switch_label())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_language(language, window, cx);
                }))
        };

        div()
            .w_full()
            .h(px(50.))
            .flex_none()
            .bg(h(BLUE))
            .border_b(px(1.))
            .border_color(h(BLUE_DARK))
            .flex()
            .justify_center()
            .child(
                div()
                    .w_full()
                    .max_w(px(1316.))
                    .h_full()
                    .px(px(24.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(9.))
                            .child(
                                div()
                                    .size(px(29.))
                                    .rounded(px(6.))
                                    .bg(h(AMBER_BG))
                                    .border_1()
                                    .border_color(h(AMBER_BORDER))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .font_family("Consolas")
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(h(BLUE_DARK))
                                    .text_size(px(14.))
                                    .child(".*"),
                            )
                            .child(
                                div()
                                    .text_color(h(WHITE))
                                    .text_size(px(20.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Debuggex"),
                            )
                            .child(
                                div()
                                    .px(px(6.))
                                    .py(px(1.))
                                    .rounded(px(3.))
                                    .bg(rgba(0xffffff26))
                                    .text_color(h(0xeaf1f8))
                                    .text_size(px(10.5))
                                    .child(lang.text("Beta", "测试版")),
                            )
                            .child(
                                div()
                                    .ml(px(6.))
                                    .px(px(7.))
                                    .py(px(2.))
                                    .rounded(px(3.))
                                    .border_1()
                                    .border_color(rgba(0xffffff40))
                                    .text_color(h(0xd9e7f4))
                                    .text_size(px(10.))
                                    .child("Rust · GPUI Kit"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(3.))
                            .child(nav_item(
                                "nav-library",
                                lang.text("Library", "示例库"),
                                Overlay::Library,
                                cx,
                            ))
                            .child(nav_item(
                                "nav-cheatsheet",
                                lang.text("Cheatsheet", "速查表"),
                                Overlay::Cheatsheet,
                                cx,
                            ))
                            .child(nav_item(
                                "nav-code",
                                lang.text("Code Snippet", "代码片段"),
                                Overlay::Code,
                                cx,
                            ))
                            .child(nav_item(
                                "nav-shortcuts",
                                lang.text("Shortcuts", "快捷键"),
                                Overlay::Shortcuts,
                                cx,
                            ))
                            .child(nav_item(
                                "nav-about",
                                lang.text("About", "关于"),
                                Overlay::About,
                                cx,
                            ))
                            .child(
                                div()
                                    .ml(px(9.))
                                    .h(px(29.))
                                    .p(px(2.))
                                    .rounded(px(5.))
                                    .bg(rgba(0x00000024))
                                    .border_1()
                                    .border_color(rgba(0xffffff33))
                                    .flex()
                                    .items_center()
                                    .gap(px(2.))
                                    .child(language_button(Language::English, cx))
                                    .child(language_button(Language::Chinese, cx)),
                            ),
                    ),
            )
    }

    fn render_subbar(&self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.language;
        let sub_btn = |id: &'static str, icon: &'static str, label: &'static str| {
            div()
                .id(id)
                .cursor_pointer()
                .h(px(33.))
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_color(h(0xffffff))
                .text_size(px(12.5))
                .border_r(px(1.))
                .border_color(h(0x8f8f8f))
                .hover(|style| style.bg(rgba(0x00000012)))
                .child(
                    div()
                        .text_color(h(0xf0f0f0))
                        .text_size(px(11.5))
                        .child(icon),
                )
                .child(label)
        };

        div()
            .w_full()
            .h(px(34.))
            .flex_none()
            .bg(h(SUBBAR))
            .border_b(px(1.))
            .border_color(h(SUBBAR_BORDER))
            .flex()
            .justify_center()
            .child(
                div()
                    .w_full()
                    .max_w(px(1316.))
                    .h_full()
                    .px(px(24.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .h_full()
                            .flex()
                            .items_center()
                            .child(
                                sub_btn("sub-share", "↗", lang.text("Share", "分享")).on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.open_overlay(Overlay::Share, window, cx)
                                    }),
                                ),
                            )
                            .child(
                                sub_btn("sub-code", "</>", lang.text("Code Snippet", "代码片段"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_overlay(Overlay::Code, window, cx)
                                    })),
                            )
                            .child(
                                sub_btn("sub-save", "⇩", lang.text("Save", "保存")).on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.save_document_dialog(window, cx)
                                    }),
                                ),
                            )
                            .child(
                                sub_btn("sub-open", "⇧", lang.text("Open", "打开")).on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.open_document_dialog(window, cx)
                                    }),
                                ),
                            )
                            .child(
                                sub_btn("sub-open-link", "↪", lang.text("Open link", "打开链接"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_overlay(Overlay::OpenLink, window, cx)
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_color(h(0x30363c))
                                    .text_size(px(11.5))
                                    .mr(px(4.))
                                    .child(
                                        lang.text(
                                            "Works offline · auto-saves",
                                            "离线可用 · 自动保存",
                                        ),
                                    ),
                            )
                            .child(
                                div()
                                    .id("sub-export-svg")
                                    .cursor_pointer()
                                    .px(px(9.))
                                    .py(px(4.))
                                    .rounded(px(3.))
                                    .border_1()
                                    .border_color(h(0x808080))
                                    .bg(h(0xbdbdbd))
                                    .text_color(h(0x24292e))
                                    .text_size(px(11.5))
                                    .hover(|style| style.bg(h(0xcfcfcf)))
                                    .child(lang.text("Export SVG", "导出 SVG"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.export_svg(window, cx)
                                    })),
                            ),
                    ),
            )
    }

    fn render_main(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.language;
        let alert = div()
            .w_full()
            .min_h(px(40.))
            .px(px(14.))
            .py(px(8.))
            .rounded(px(4.))
            .bg(h(ALERT_BG))
            .border_1()
            .border_color(h(ALERT_BORDER))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .child(
                        div()
                            .size(px(18.))
                            .rounded(px(9.))
                            .bg(h(0x7fb47b))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(h(WHITE))
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .child("i"),
                    )
                    .child(
                        div()
                            .text_color(h(ALERT_INK))
                            .text_size(px(12.5))
                            .child(lang.text(
                                "Visual regex workbench — draw the expression, pick a start position, and see every capture.",
                                "可视化正则工作台——画出表达式，选择起点，查看每个捕获组。",
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .flex_none()
                    .child(flavor_pill(Flavor::JavaScript, self.flavor))
                    .child(flavor_pill(Flavor::Python, self.flavor))
                    .child(flavor_pill(Flavor::Pcre, self.flavor)),
            );

        let quick_ids = ["email", "ipv4", "url", "duplicate", "logline", "semver"];
        let all_samples = samples();
        let quick_buttons: Vec<AnyElement> = quick_ids
            .iter()
            .filter_map(|id| all_samples.iter().find(|s| s.id == *id).cloned())
            .enumerate()
            .map(|(i, sample)| {
                let title = sample.localized_title(lang);
                div()
                    .id(("quick-sample", i))
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(h(BORDER_LIGHT))
                    .bg(h(WHITE))
                    .text_color(h(BLUE_LINK))
                    .text_size(px(12.))
                    .hover(|style| style.bg(h(HOVER)).border_color(h(0x9bb3c9)))
                    .child(title)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.apply_sample(&sample, window, cx);
                    }))
                    .into_any_element()
            })
            .collect();

        div()
            .id("main-scroll")
            .w_full()
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(1316.))
                            .px(px(24.))
                            .pt(px(14.))
                            .pb(px(22.))
                            .v_flex()
                            .gap(px(12.))
                            .child(alert)
                            .child(self.render_workspace(window, cx))
                            .child(
                                div()
                                    .v_flex()
                                    .gap(px(7.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_color(h(0x313b45))
                                                    .text_size(px(12.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(lang.text("Quick examples", "快捷示例")),
                                            )
                                            .child(
                                                div()
                                                    .id("quick-browse-all")
                                                    .cursor_pointer()
                                                    .text_color(h(BLUE_LINK))
                                                    .text_size(px(12.))
                                                    .hover(|style| style.text_color(h(BLUE_DARK)))
                                                    .child(lang.text("Browse the full library →", "浏览完整示例库 →"))
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.open_overlay(Overlay::Library, window, cx)
                                                    })),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .items_center()
                                            .gap(px(7.))
                                            .children(quick_buttons),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .pt(px(4.))
                                    .border_t(px(1.))
                                    .border_color(h(0xe1e1e1))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_color(h(0x7b838c))
                                    .text_size(px(11.))
                                    .child(lang.text(
                                        "Debuggex · native Rust / GPUI Kit remake · inspired by debuggex.com",
                                        "Debuggex · Rust / GPUI Kit 原生重制 · 灵感来自 debuggex.com",
                                    ))
                                    .child(lang.text(
                                        "Ctrl+L Library   ·   F1 / Ctrl+Alt+H Cheatsheet   ·   Ctrl+S Save   ·   Ctrl+O Open",
                                        "Ctrl+L 示例库   ·   F1 / Ctrl+Alt+H 速查表   ·   Ctrl+S 保存   ·   Ctrl+O 打开",
                                    )),
                            ),
                    ),
            )
    }
}

fn flavor_pill(flavor: Flavor, current: Flavor) -> Div {
    let active = flavor == current;
    div()
        .px(px(6.))
        .py(px(2.))
        .rounded(px(9.))
        .border_1()
        .when(active, |s| {
            s.bg(h(0xc4dfc0))
                .border_color(h(0x98be93))
                .text_color(h(0x275d30))
        })
        .when(!active, |s| {
            s.bg(h(0xeaf3e7))
                .border_color(h(0xd5e5d0))
                .text_color(h(0x58805a))
        })
        .text_size(px(10.))
        .child(flavor.name())
}

impl RustgexApp {
    fn render_workspace(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let lang = self.language;
        let title = self.title.clone();
        let description = self.description.clone();
        let title_row = div()
            .h(px(28.))
            .px(px(5.))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .id("edit-details-link")
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .rounded(px(3.))
                    .px(px(2.))
                    .hover(|style| style.bg(rgba(0x0000000a)))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(h(0x222233))
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(h(0x7a8089))
                            .child(description),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(h(0x8a949e))
                            .child(lang.text("✎ Edit details", "✎ 编辑详情")),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_overlay(Overlay::Details, window, cx)
                    })),
            )
            .child(
                div()
                    .id("share-title-link")
                    .cursor_pointer()
                    .text_size(px(12.))
                    .text_color(h(BLUE_LINK))
                    .hover(|style| style.text_color(h(BLUE_DARK)))
                    .child(lang.text("Share this expression", "分享这条正则"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_overlay(Overlay::Share, window, cx)
                    })),
            );

        let viewport = self.render_viewport(window, cx);
        let controls = self.render_controls(window, cx);
        let result_row = self.render_result_row();
        let regex_editor = self.render_editor(true);
        let error_row = self.render_error_row();
        let test_editor = self.render_editor(false);
        let slider_row = self.render_slider_row(cx);
        let preview = self.render_preview();

        div()
            .w_full()
            .v_flex()
            .gap(px(8.))
            .p(px(8.))
            .rounded(px(4.))
            .bg(h(CARD))
            .border_1()
            .border_color(h(CARD_BORDER))
            .child(title_row)
            .child(viewport)
            .child(controls)
            .child(regex_editor)
            .child(error_row)
            .child(result_row)
            .child(test_editor)
            .child(slider_row)
            .child(preview)
    }

    fn render_viewport(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let lang = self.language;
        let viewport_w: f32 =
            (f32::from(window.viewport_size().width) - 48.0).clamp(640.0, 1316.0) - 20.0;
        let viewport_h: f32 = 304.0;

        let content: AnyElement = if self.analysis.parse_error.is_some()
            || self.analysis.diagram.is_none()
        {
            let message = self
                .analysis
                .engine_error
                .as_ref()
                .map(|e| e.message.clone())
                .or_else(|| self.analysis.parse_error.as_ref().map(|e| e.to_string()))
                .unwrap_or_else(|| {
                    lang.choose(
                        "The pattern could not be visualized.",
                        "无法将这条正则绘制成图示。",
                    )
                });
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .child(
                    div()
                        .size(px(34.))
                        .rounded(px(17.))
                        .bg(h(DANGER_BG))
                        .border_1()
                        .border_color(h(0xf1c4c0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(h(DANGER))
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(18.))
                        .child("!"),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(h(0x39424b))
                        .child(lang.text("Couldn't visualize this pattern", "无法绘制这条正则")),
                )
                .child(
                    div()
                        .max_w(px(viewport_w - 60.))
                        .text_color(h(DANGER))
                        .text_size(px(12.))
                        .text_center()
                        .child(message.clone()),
                )
                .into_any_element()
        } else if !self.visual_mode {
            let text = self
                .analysis
                .ast
                .as_ref()
                .map(|ast| describe_language(ast, lang))
                .unwrap_or_default();
            div()
                .id("text-mode-scroll")
                .size_full()
                .overflow_y_scroll()
                .child(
                    div()
                        .p(px(18.))
                        .font_family("Consolas")
                        .text_size(px(12.5))
                        .text_color(h(0x2b3440))
                        .children(text.lines().map(|line| {
                            div().min_h(px(19.)).child(if line.is_empty() {
                                " ".to_string()
                            } else {
                                line.to_string()
                            })
                        })),
                )
                .into_any_element()
        } else if let (Some(diagram), Some(image)) = (&self.analysis.diagram, &self.diagram_image) {
            let fit = fit_scale_for(diagram, viewport_w, viewport_h);
            let scale = self.zoom.unwrap_or(fit);
            let display_w = diagram.width * scale;
            let display_h = diagram.height * scale;
            let col_w = viewport_w.max(display_w + 4.0);
            let row_h = (viewport_h - 2.0).max(display_h + 4.0);
            let pic = img(image.clone()).w(px(display_w)).h(px(display_h));
            div()
                .id("diagram-scroll-y")
                .size_full()
                .overflow_y_scroll()
                .child(
                    div()
                        .id("diagram-scroll-x")
                        .overflow_x_scroll()
                        .w_full()
                        .child(
                            div()
                                .w(px(col_w))
                                .h(px(row_h))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(pic),
                        ),
                )
                .into_any_element()
        } else {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(h(MUTED))
                .child(lang.text(
                    "The diagram bitmap could not be rendered.",
                    "无法渲染图示位图。",
                ))
                .into_any_element()
        };

        let fit = self
            .analysis
            .diagram
            .as_ref()
            .map(|d| fit_scale_for(d, viewport_w, viewport_h))
            .unwrap_or(1.0);
        let scale = self.zoom.unwrap_or(fit);
        let percent = format!("{}%", (scale * 100.0).round() as i32);

        let mode_visual = div()
            .id("mode-visual")
            .cursor_pointer()
            .h(px(23.))
            .px(px(8.))
            .rounded(px(3.))
            .flex()
            .items_center()
            .text_size(px(11.))
            .when(self.visual_mode, |s| s.bg(h(BLUE)).text_color(h(WHITE)))
            .when(!self.visual_mode, |s| {
                s.text_color(h(0x4d5862)).hover(|st| st.bg(h(HOVER)))
            })
            .child(lang.text("Visual", "图示"))
            .on_click(cx.listener(|this, _, _window, cx| {
                this.visual_mode = true;
                cx.notify();
            }));
        let mode_text = div()
            .id("mode-text")
            .cursor_pointer()
            .h(px(23.))
            .px(px(8.))
            .rounded(px(3.))
            .flex()
            .items_center()
            .text_size(px(11.))
            .when(!self.visual_mode, |s| s.bg(h(BLUE)).text_color(h(WHITE)))
            .when(self.visual_mode, |s| {
                s.text_color(h(0x4d5862)).hover(|st| st.bg(h(HOVER)))
            })
            .child(lang.text("Text", "文本"))
            .on_click(cx.listener(|this, _, _window, cx| {
                this.visual_mode = false;
                cx.notify();
            }));

        let zoom_out = div()
            .id("zoom-out")
            .cursor_pointer()
            .size(px(23.))
            .rounded(px(3.))
            .flex()
            .items_center()
            .justify_center()
            .text_color(h(0x3e4953))
            .hover(|st| st.bg(h(HOVER)))
            .child("−")
            .on_click(cx.listener(move |this, _, _window, cx| {
                let cur = this.zoom.unwrap_or(fit);
                this.zoom = Some((cur * 0.84).clamp(0.15, 3.0));
                cx.notify();
            }));
        let zoom_fit = div()
            .id("zoom-fit")
            .cursor_pointer()
            .h(px(23.))
            .px(px(7.))
            .rounded(px(3.))
            .flex()
            .items_center()
            .text_color(h(0x3e4953))
            .text_size(px(11.))
            .hover(|st| st.bg(h(HOVER)))
            .child(percent)
            .on_click(cx.listener(|this, _, _window, cx| {
                this.zoom = None;
                cx.notify();
            }));
        let zoom_in = div()
            .id("zoom-in")
            .cursor_pointer()
            .size(px(23.))
            .rounded(px(3.))
            .flex()
            .items_center()
            .justify_center()
            .text_color(h(0x3e4953))
            .hover(|st| st.bg(h(HOVER)))
            .child("+")
            .on_click(cx.listener(move |this, _, _window, cx| {
                let cur = this.zoom.unwrap_or(fit);
                this.zoom = Some((cur * 1.18).clamp(0.15, 3.0));
                cx.notify();
            }));
        let fit_btn = div()
            .id("zoom-reset-fit")
            .cursor_pointer()
            .h(px(23.))
            .px(px(7.))
            .rounded(px(3.))
            .flex()
            .items_center()
            .text_color(h(BLUE_LINK))
            .text_size(px(11.))
            .hover(|st| st.bg(h(HOVER)))
            .child(lang.text("Fit", "适应"))
            .on_click(cx.listener(|this, _, _window, cx| {
                this.zoom = None;
                cx.notify();
            }));

        div()
            .relative()
            .w_full()
            .h(px(viewport_h))
            .rounded(px(2.))
            .border_1()
            .border_color(h(0x8c8c8c))
            .bg(h(WHITE))
            .overflow_hidden()
            .child(content)
            .child(
                div()
                    .absolute()
                    .top(px(8.))
                    .right(px(8.))
                    .occlude()
                    .h(px(29.))
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .rounded(px(5.))
                    .bg(rgba(0xf9fafbf2))
                    .border_1()
                    .border_color(h(0xd6dce2))
                    .shadow_sm()
                    .child(mode_visual)
                    .child(mode_text)
                    .child(div().w(px(1.)).h(px(15.)).bg(h(0xd6dce2)).mx(px(3.)))
                    .child(zoom_out)
                    .child(zoom_fit)
                    .child(zoom_in)
                    .child(fit_btn),
            )
    }

    fn render_controls(&self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let lang = self.language;
        let mut flavor_options = Vec::new();
        for (index, option) in Flavor::ALL.into_iter().enumerate() {
            let selected = option == self.flavor;
            flavor_options.push(
                div()
                    .id(("flavor-option", index))
                    .cursor_pointer()
                    .px(px(9.))
                    .py(px(7.))
                    .rounded(px(3.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(12.5))
                    .when(selected, |s| {
                        s.bg(h(0xe9f1f8))
                            .text_color(h(BLUE_DARK))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!selected, |s| {
                        s.text_color(h(0x263340)).hover(|st| st.bg(h(HOVER)))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .size(px(18.))
                                    .rounded(px(4.))
                                    .bg(h(if option == Flavor::JavaScript {
                                        0xf3d77b
                                    } else if option == Flavor::Python {
                                        0x78a9d1
                                    } else {
                                        0x7b9f73
                                    }))
                                    .text_color(h(0x21303f))
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::BOLD)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(match option {
                                        Flavor::JavaScript => "JS",
                                        Flavor::Python => "Py",
                                        Flavor::Pcre => "PC",
                                    }),
                            )
                            .child(option.name()),
                    )
                    .when(selected, |s| {
                        s.child(div().text_color(h(BLUE_LINK)).child("✓"))
                    })
                    .on_click(cx.listener(move |this, _, _window, cx| this.set_flavor(option, cx))),
            );
        }
        let flavor_menu = self.flavor_menu.then(|| {
            deferred(
                div()
                    .absolute()
                    .top(px(33.))
                    .left(px(0.))
                    .w(px(226.))
                    .p(px(5.))
                    .v_flex()
                    .gap(px(2.))
                    .rounded(px(5.))
                    .bg(h(WHITE))
                    .border_1()
                    .border_color(h(0xb5c0ca))
                    .shadow_lg()
                    .occlude()
                    .child(
                        div()
                            .px(px(8.))
                            .pt(px(4.))
                            .pb(px(5.))
                            .text_color(h(0x7a848e))
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(lang.text("REGEX FLAVOUR", "正则风味")),
                    )
                    .children(flavor_options),
            )
            .with_priority(100)
        });

        let flavor_button = div()
            .id("flavor-button")
            .cursor_pointer()
            .w(px(196.))
            .h(px(31.))
            .px(px(10.))
            .rounded(px(2.))
            .bg(h(WHITE))
            .border_1()
            .border_color(h(if self.flavor_menu { 0x5a89b4 } else { 0x8b8b8b }))
            .flex()
            .items_center()
            .justify_between()
            .text_color(h(0x1d242b))
            .text_size(px(12.5))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(div().size(px(8.)).rounded(px(4.)).bg(h(match self.flavor {
                        Flavor::JavaScript => 0xe4bd48,
                        Flavor::Python => 0x4f8bc0,
                        Flavor::Pcre => 0x5f8c5a,
                    })))
                    .child(self.flavor.name()),
            )
            .child(
                div()
                    .text_color(h(0x606a74))
                    .text_size(px(10.))
                    .child(if self.flavor_menu { "▴" } else { "▾" }),
            )
            .on_click(cx.listener(|this, _, _window, cx| {
                this.flavor_menu = !this.flavor_menu;
                this.flags_menu = false;
                cx.notify();
            }));

        let enabled_flags = self.flags.enabled_chars(self.flavor);
        let flags_word = lang.text("Flags", "标志");
        let flags_label = if enabled_flags.is_empty() {
            flags_word.to_string()
        } else {
            format!(
                "{flags_word} · {}",
                enabled_flags.iter().collect::<String>()
            )
        };
        let flag_items: Vec<AnyElement> = self
            .flavor
            .flags()
            .iter()
            .map(|def| {
                let token = def.token;
                let checked = self.flags.is_set(token);
                let ch = def.ch;
                let hint = def.localized_hint(lang);
                div()
                    .id(format!("flag-{}", ch))
                    .cursor_pointer()
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(px(3.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .hover(|st| st.bg(h(HOVER)))
                    .child(
                        div()
                            .size(px(15.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(h(if checked { BLUE } else { 0x9aa5b0 }))
                            .when(checked, |s| s.bg(h(BLUE)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(h(WHITE))
                            .text_size(px(10.))
                            .child(if checked { "✓" } else { "" }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(h(0x26303a))
                            .child(hint),
                    )
                    .child(
                        div()
                            .font_family("Consolas")
                            .text_size(px(11.))
                            .text_color(h(0x73808c))
                            .child(format!("({ch})")),
                    )
                    .on_click(cx.listener(move |this, _, _window, cx| this.toggle_flag(token, cx)))
                    .into_any_element()
            })
            .collect();
        let flags_menu = self.flags_menu.then(|| {
            deferred(
                div()
                    .absolute()
                    .top(px(33.))
                    .right(px(0.))
                    .w(px(246.))
                    .p(px(6.))
                    .v_flex()
                    .gap(px(2.))
                    .rounded(px(5.))
                    .bg(h(WHITE))
                    .border_1()
                    .border_color(h(0xb5c0ca))
                    .shadow_lg()
                    .occlude()
                    .child(
                        div()
                            .px(px(8.))
                            .pt(px(3.))
                            .pb(px(5.))
                            .text_color(h(0x7a848e))
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(lang.choose(
                                format!("{} FLAGS", self.flavor.name().to_uppercase()),
                                format!("{} 标志", self.flavor.name()),
                            )),
                    )
                    .children(flag_items)
                    .child(
                        div()
                            .mt(px(2.))
                            .pt(px(6.))
                            .px(px(8.))
                            .border_t(px(1.))
                            .border_color(h(0xe3e7eb))
                            .text_color(h(0x7a848e))
                            .text_size(px(10.5))
                            .child(lang.text(
                                "Flags are applied to the whole pattern.",
                                "标志作用于整条正则。",
                            )),
                    ),
            )
            .with_priority(100)
        });

        let flags_button = div()
            .id("flags-button")
            .cursor_pointer()
            .w(px(174.))
            .h(px(31.))
            .px(px(10.))
            .rounded(px(2.))
            .bg(h(WHITE))
            .border_1()
            .border_color(h(if self.flags_menu { 0x5a89b4 } else { 0x8b8b8b }))
            .flex()
            .items_center()
            .justify_between()
            .text_color(h(0x1d242b))
            .text_size(px(12.5))
            .child(flags_label)
            .child(
                div()
                    .text_color(h(0x606a74))
                    .text_size(px(10.))
                    .child(if self.flags_menu { "▴" } else { "▾" }),
            )
            .on_click(cx.listener(|this, _, _window, cx| {
                this.flags_menu = !this.flags_menu;
                this.flavor_menu = false;
                cx.notify();
            }));

        let cheatsheet_hint = self
            .analysis
            .ast
            .as_ref()
            .map(|_| {
                lang.choose(
                    "Visual grammar · click Text to inspect the AST",
                    "可视化语法 · 点击“文本”查看 AST",
                )
            })
            .unwrap_or_else(|| lang.choose("Pattern grammar", "正则语法"));

        div()
            .h(px(34.))
            .px(px(5.))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .relative()
                            .child(flavor_button)
                            .when_some(flavor_menu, |parent, menu| parent.child(menu)),
                    )
                    .child(
                        div()
                            .id("view-cheatsheet-link")
                            .cursor_pointer()
                            .px(px(4.))
                            .py(px(3.))
                            .rounded(px(3.))
                            .text_color(h(BLUE_LINK))
                            .text_size(px(12.))
                            .hover(|st| st.bg(rgba(0xffffff88)).text_color(h(BLUE_DARK)))
                            .child(lang.text("View Cheatsheet", "查看速查表"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_overlay(Overlay::Cheatsheet, window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .child(
                        div()
                            .text_color(h(0x7a838c))
                            .text_size(px(11.))
                            .child(cheatsheet_hint),
                    )
                    .child(
                        div()
                            .relative()
                            .child(flags_button)
                            .when_some(flags_menu, |parent, menu| parent.child(menu)),
                    ),
            )
    }

    fn render_editor(&self, is_regex: bool) -> Div {
        let text = if is_regex {
            &self.pattern
        } else {
            &self.test_text
        };
        let line_count = text.lines().count().clamp(1, 4);
        let numbers: Vec<AnyElement> = (1..=line_count)
            .map(|n| {
                div()
                    .h(px(20.))
                    .w_full()
                    .flex()
                    .justify_end()
                    .pr(px(6.))
                    .text_color(h(0x7f888f))
                    .text_size(px(11.))
                    .font_family("Consolas")
                    .child(n.to_string())
                    .into_any_element()
            })
            .collect();
        let input = if is_regex {
            &self.regex_input
        } else {
            &self.test_input
        };
        let editor = Textarea::new(input)
            .appearance(false)
            .bordered(false)
            .h(px(62.))
            .w_full()
            .font_family("Consolas")
            .text_size(px(14.));
        // The Result editor owns keyboard focus, so GPUI does not paint a
        // caret in the pattern field. Draw one magenta bar per active NFA
        // state (and at the end when accepting) over the pattern glyphs;
        // several bars can be visible at once when loops keep paths alive.
        let marker_positions: Vec<(usize, usize)> = if is_regex {
            self.regex_markers
                .iter()
                .filter_map(|marker| {
                    let prefix = self.pattern.get(..(*marker).min(self.pattern.len()))?;
                    let mut line = 0usize;
                    let mut col = 0usize;
                    for ch in prefix.chars() {
                        match ch {
                            '\n' => {
                                line += 1;
                                col = 0;
                            }
                            '\t' => col += 4,
                            _ => col += 1,
                        }
                    }
                    Some((line, col))
                })
                .collect()
        } else {
            Vec::new()
        };
        let pattern_markers = marker_positions.into_iter().map(|(line, col)| {
            div()
                .absolute()
                // Vertically centre the progress line on the 14px text row
                // (glyph ink spans roughly rows 596–608 in the 62px editor).
                .top(px(11.5 + line as f32 * 20.0))
                .left(px(10.0 + col as f32 * 7.72))
                .w(px(2.))
                .h(px(20.))
                .rounded(px(1.))
                .bg(h(0xd544d5))
        });
        div()
            .w_full()
            .h(px(62.))
            .rounded(px(2.))
            .border_1()
            .border_color(h(0x888888))
            .bg(h(WHITE))
            .flex()
            .overflow_hidden()
            .child(
                div()
                    .w(px(34.))
                    .h_full()
                    .flex_none()
                    .bg(h(0xe9e9e9))
                    .border_r(px(1.))
                    .border_color(h(0xd2d2d2))
                    .pt(px(8.))
                    .flex()
                    .flex_col()
                    .children(numbers),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w(px(0.))
                    .h_full()
                    .pt(px(2.))
                    .child(editor)
                    .children(pattern_markers),
            )
    }

    fn render_error_row(&self) -> Div {
        let message = self
            .analysis
            .engine_error
            .as_ref()
            .map(|e| e.message.clone())
            .or_else(|| self.analysis.parse_error.as_ref().map(|e| e.to_string()));
        div()
            .h(px(19.))
            .px(px(4.))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(11.5))
            .when(message.is_some(), |s| s.text_color(h(DANGER)))
            .when(message.is_none(), |s| s.text_color(h(0xb8c0c6)))
            .child(message.unwrap_or_else(|| " ".to_string()))
    }

    fn render_result_row(&self) -> Div {
        let lang = self.language;
        let count = self.test_text.chars().count();
        let (label, color, bg, detail): (String, u32, u32, String) =
            if self.analysis.engine_error.is_some() {
                (
                    lang.choose("Not run", "未运行"),
                    DANGER,
                    DANGER_BG,
                    lang.choose(
                        "Fix the pattern to test a match.",
                        "请先修正正则，再测试匹配。",
                    ),
                )
            } else if let Some(m) = &self.analysis.match_result {
                if m.is_empty() {
                    (
                        lang.choose("Empty match", "空匹配"),
                        WARNING,
                        WARNING_BG,
                        lang.choose(
                            "The pattern matched zero characters at the slider.",
                            "该正则在滑块位置匹配了零个字符。",
                        ),
                    )
                } else {
                    (
                        lang.choose("Matches", "匹配"),
                        SUCCESS,
                        SUCCESS_BG,
                        lang.choose(
                            "starting at the black triangle slider",
                            "从黑三角滑块位置开始",
                        ),
                    )
                }
            } else {
                (
                    lang.choose("Does not match", "不匹配"),
                    DANGER,
                    DANGER_BG,
                    lang.choose(
                        "starting at the black triangle slider",
                        "从黑三角滑块位置开始",
                    ),
                )
            };
        div()
            .h(px(23.))
            .px(px(5.))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(h(0x202a33))
                            .child(lang.text("Result:", "结果：")),
                    )
                    .child(
                        div()
                            .px(px(7.))
                            .py(px(1.))
                            .rounded(px(3.))
                            .bg(h(bg))
                            .text_color(h(color))
                            .text_size(px(12.))
                            .font_weight(FontWeight::BOLD)
                            .child(label),
                    )
                    .child(
                        div()
                            .text_color(h(0x5e6871))
                            .text_size(px(11.5))
                            .child(detail.to_string()),
                    ),
            )
            .child(
                div()
                    .px(px(7.))
                    .py(px(2.))
                    .rounded(px(3.))
                    .bg(h(0xdfdfdf))
                    .text_color(h(0x4f5963))
                    .text_size(px(11.))
                    .font_family("Consolas")
                    .child(lang.choose(
                        format!("start {} / {}", self.start_at.min(count), count),
                        format!("起点 {} / {}", self.start_at.min(count), count),
                    )),
            )
    }

    fn render_slider_row(&self, cx: &mut Context<Self>) -> Div {
        let count = self.test_text.chars().count();
        let start = self.start_at.min(count);
        let step = self.step.min(count);
        let start_pct = if count == 0 {
            0.0
        } else {
            start as f32 / count as f32
        };
        let step_pct = if count == 0 {
            0.0
        } else {
            step as f32 / count as f32
        };
        let lang = self.language;

        // Both handles are white round knobs with a black triangle and a label
        // underneath, like Debuggex's `startslider.png` / `slider.png`. The
        // narrower START knob is added first; the wider POSITION knob is added
        // last and covers it completely when both sit on the same character.
        // That stacking is what makes a fresh POSITION drag leave the match
        // anchored at START, while exposing START is what changes the result.
        let knob = || {
            div()
                .mt(px(6.))
                .ml(px(14.))
                .size(px(18.))
                .rounded(px(9.))
                .bg(h(0xfafafa))
                .border_1()
                .border_color(h(0xc7c7c7))
                .shadow_sm()
        };
        let label_plate = |caption: &'static str| {
            div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .bg(h(CARD))
                .child(div().text_color(h(0x1a1a1a)).text_size(px(6.5)).child("▲"))
                .child(
                    div()
                        .text_color(h(0x242424))
                        .text_size(px(7.2))
                        .child(caption),
                )
        };

        let start_handle = div()
            .id("start-at-handle")
            .absolute()
            .top(px(0.))
            .left(relative(start_pct))
            .w(px(46.))
            .h(px(46.))
            .flex_none()
            .flex_col()
            .items_center()
            .cursor_pointer()
            .child(knob())
            .child(label_plate(lang.text("START", "起点")))
            .on_drag(StartDrag, |_, _, _, cx| cx.new(|_| SliderGhost));

        // POSITION (the Step handle) is topmost. Dragging it moves the magenta
        // range and the readout, but never modifies `start_at`.
        let step_handle = div()
            .id("position-handle")
            .absolute()
            .top(px(0.))
            .left(relative(step_pct))
            .w(px(46.))
            .h(px(46.))
            .flex_none()
            .flex_col()
            .items_center()
            .cursor_pointer()
            .child(knob())
            .child(label_plate(lang.text("POSITION", "位置")))
            .on_drag(StepDrag, |_, _, _, cx| cx.new(|_| SliderGhost));

        // Both wrappers are 46px wide and start one pixel inside the track.
        // Their knobs are centred, so character 0 sits at x=24 and the last
        // character at width-24. POSITION comes last and therefore owns every
        // pointer event whenever the two knobs share a position.
        let handle_rail = div()
            .absolute()
            .top(px(0.))
            .bottom(px(0.))
            .left(px(1.))
            .right(px(47.))
            .child(start_handle)
            .child(step_handle);

        // The base rail runs from the first knob centre to the last. When
        // POSITION is to the right of START, the covered range is magenta, just
        // like Debuggex's powerSlider range between its START and POSITION
        // knobs (the webpage implements the POSITION handle as "Step").
        let line_rail = div()
            .absolute()
            .left(px(SLIDER_INSET))
            .right(px(SLIDER_INSET))
            .top(px(14.))
            .h(px(2.))
            .child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .h(px(2.))
                    .rounded(px(1.))
                    .bg(h(0x3f3f3f)),
            )
            .when(step > start, |rail| {
                rail.child(
                    div()
                        .absolute()
                        .left(relative(start_pct))
                        .w(relative(step_pct - start_pct))
                        .h(px(2.))
                        .rounded(px(1.))
                        .bg(h(0xd544d5)),
                )
            });

        div()
            .h(px(48.))
            .px(px(4.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .id("position-track")
                    .relative()
                    .flex_1()
                    .min_w(px(0.))
                    .h(px(46.))
                    .on_drag_move::<StartDrag>(cx.listener(
                        |this, event: &DragMoveEvent<StartDrag>, _window, cx| {
                            let count = this.test_text.chars().count();
                            let value = slider_value_at(
                                f32::from(event.event.position.x),
                                f32::from(event.bounds.origin.x),
                                f32::from(event.bounds.size.width),
                                count,
                            );
                            if this.start_at != value {
                                this.start_at = value;
                                this.recompute(cx);
                            }
                        },
                    ))
                    .on_drag_move::<StepDrag>(cx.listener(
                        |this, event: &DragMoveEvent<StepDrag>, window, cx| {
                            let count = this.test_text.chars().count();
                            let value = slider_value_at(
                                f32::from(event.event.position.x),
                                f32::from(event.bounds.origin.x),
                                f32::from(event.bounds.size.width),
                                count,
                            );
                            if this.step != value {
                                this.step = value;
                                this.sync_test_cursor_to_step(window, cx);
                                this.sync_regex_marker(cx);
                                this.rebuild_highlighted_diagram();
                                cx.notify();
                            }
                        },
                    ))
                    .child(line_rail)
                    .child(handle_rail),
            )
            .child(
                div()
                    .w(px(122.))
                    .flex_none()
                    .v_flex()
                    .items_end()
                    .font_family("Consolas")
                    .text_size(px(10.5))
                    .child(div().text_color(h(0x3e4953)).child(lang.choose(
                        format!("Start  {start} / {count}"),
                        format!("起点  {start} / {count}"),
                    )))
                    .child(div().text_color(h(0x6d7c89)).child(lang.choose(
                        format!("Position  {step} / {count}"),
                        format!("位置  {step} / {count}"),
                    ))),
            )
    }

    fn preview_runs(&self) -> Vec<PreviewRun> {
        const LIMIT: usize = 1200;
        let mut runs: Vec<PreviewRun> = Vec::new();
        let matches = &self.analysis.all_matches;
        let total = self.test_text.chars().count();
        let shown = total.min(LIMIT);
        for (index, ch) in self.test_text.chars().take(LIMIT).enumerate() {
            // Zero-width matches get a thin green caret so they remain visible.
            if matches.iter().any(|m| m.is_empty() && m.start == index) {
                runs.push(PreviewRun {
                    text: "▏".to_string(),
                    bg: Some(0x15803d),
                    fg: WHITE,
                });
            }
            let mut bg: Option<u32> = None;
            let mut fg = INK;
            let mut participating: Vec<&rustgex_core::CaptureSpan> = Vec::new();
            for m in matches {
                if index < m.start || index >= m.end {
                    continue;
                }
                bg = Some(0xe5f4e8);
                fg = 0x14532d;
                for cap in &m.captures {
                    if index >= cap.start && index < cap.end {
                        participating.push(cap);
                    }
                }
            }
            // The innermost participating capture gets the strongest colour.
            if let Some(cap) = participating
                .into_iter()
                .min_by_key(|c| (c.end.saturating_sub(c.start), std::cmp::Reverse(c.group)))
            {
                let (b, f) = capture_color(cap.group);
                bg = Some(b);
                fg = f;
            }
            let shown = match ch {
                '\n' => "↵".to_string(),
                '\r' => "␍".to_string(),
                '\t' => "→".to_string(),
                c => c.to_string(),
            };
            if let Some(last) = runs.last_mut()
                && last.bg == bg
                && last.fg == fg
            {
                last.text.push_str(&shown);
                continue;
            }
            runs.push(PreviewRun {
                text: shown,
                bg,
                fg,
            });
        }
        if matches.iter().any(|m| m.is_empty() && m.start == shown) {
            runs.push(PreviewRun {
                text: "▏".to_string(),
                bg: Some(0x15803d),
                fg: WHITE,
            });
        }
        runs
    }

    fn render_preview(&self) -> Div {
        let lang = self.language;
        let matches = &self.analysis.all_matches;
        let mut legend: Vec<AnyElement> = Vec::new();
        if !matches.is_empty() {
            legend.push(
                legend_chip(lang.text("Full match", "完整匹配"), 0xe5f4e8, 0x14532d)
                    .into_any_element(),
            );
        } else {
            legend.push(
                legend_chip(
                    lang.text("No matches in the test string", "测试字符串中没有匹配"),
                    0xeff1f3,
                    0x7f8993,
                )
                .into_any_element(),
            );
        }
        if !matches.is_empty() {
            // One legend entry per capture group across all global matches.
            // The chip previews the first participating capture's text.
            let mut groups: std::collections::BTreeMap<usize, (Option<String>, Option<String>)> =
                std::collections::BTreeMap::new();
            for m in matches {
                for cap in &m.captures {
                    let entry = groups.entry(cap.group).or_insert((cap.name.clone(), None));
                    if entry.0.is_none() {
                        entry.0 = cap.name.clone();
                    }
                    if entry.1.is_none() {
                        entry.1 = Some(cap.text.clone());
                    }
                }
                for (group, name) in &m.unmatched_groups {
                    let entry = groups.entry(*group).or_insert((name.clone(), None));
                    if entry.0.is_none() {
                        entry.0 = name.clone();
                    }
                }
            }
            for (group, (name, first_text)) in groups {
                let group_word = lang.text("Group", "捕获组");
                let label = match &name {
                    Some(name) => format!("{group_word} {group} · {name}"),
                    None => format!("{group_word} {group}"),
                };
                if let Some(text) = first_text {
                    let (bg, fg) = capture_color(group);
                    let preview = if text.chars().count() > 18 {
                        format!("{}…", text.chars().take(17).collect::<String>())
                    } else {
                        text
                    };
                    legend.push(
                        div()
                            .px(px(6.))
                            .py(px(2.))
                            .rounded(px(3.))
                            .bg(h(bg))
                            .text_color(h(fg))
                            .text_size(px(10.5))
                            .font_family("Consolas")
                            .child(format!("{label}  “{preview}”"))
                            .into_any_element(),
                    );
                } else {
                    let unset = lang.text(" (not set)", "（未参与）");
                    legend.push(
                        div()
                            .px(px(6.))
                            .py(px(2.))
                            .rounded(px(3.))
                            .bg(h(0xeef0f2))
                            .text_color(h(0x78828c))
                            .text_size(px(10.5))
                            .child(format!("{label}{unset}"))
                            .into_any_element(),
                    );
                }
            }
        }
        let status = if self.analysis.engine_error.is_some() {
            (lang.text("No preview", "暂无预览"), h(0x8b949e))
        } else if self.test_text.is_empty() && matches.is_empty() {
            (
                lang.text("Test string is empty", "测试字符串为空"),
                h(0x8b949e),
            )
        } else if !matches.is_empty() {
            (
                lang.text("All matches highlighted", "已高亮全部匹配"),
                h(SUCCESS),
            )
        } else {
            (
                lang.text("No match in the test string", "测试字符串中没有匹配"),
                h(0x8b6b40),
            )
        };
        let char_count = self.test_text.chars().count();
        let runs = self.preview_runs();

        div()
            .w_full()
            .v_flex()
            .gap(px(6.))
            .p(px(9.))
            .rounded(px(3.))
            .bg(h(0xfbfcfd))
            .border_1()
            .border_color(h(0xd6dce1))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_color(h(0x5e6973))
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(lang.text("MATCH HIGHLIGHTS", "匹配高亮")),
                            )
                            .child(
                                div()
                                    .text_color(status.1)
                                    .text_size(px(11.))
                                    .child(status.0),
                            ),
                    )
                    .child(
                        div()
                            .text_color(h(0x8a949d))
                            .text_size(px(10.5))
                            .child(lang.choose(
                                if char_count > 1200 {
                                    "Showing first 1,200 characters".to_string()
                                } else {
                                    format!("{char_count} characters")
                                },
                                if char_count > 1200 {
                                    "仅显示前 1,200 个字符".to_string()
                                } else {
                                    format!("{char_count} 个字符")
                                },
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(5.))
                    .children(legend),
            )
            .child(
                div()
                    .w_full()
                    .min_h(px(30.))
                    .px(px(9.))
                    .py(px(7.))
                    .rounded(px(3.))
                    .bg(h(WHITE))
                    .border_1()
                    .border_color(h(0xe1e5e9))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .font_family("Consolas")
                    .text_size(px(13.))
                    .children(if runs.is_empty() {
                        vec![
                            div()
                                .text_color(h(0x99a2aa))
                                .font_family("Segoe UI")
                                .text_size(px(12.))
                                .child(lang.text(
                                    "Type a test string above to see the match here.",
                                    "在上方输入测试字符串，这里会显示匹配高亮。",
                                ))
                                .into_any_element(),
                        ]
                    } else {
                        runs.into_iter()
                            .map(|run| {
                                div()
                                    .px(px(0.5))
                                    .py(px(1.))
                                    .rounded(px(2.))
                                    .when_some(run.bg, |s, bg| s.bg(h(bg)))
                                    .text_color(h(run.fg))
                                    .child(run.text)
                                    .into_any_element()
                            })
                            .collect()
                    }),
            )
    }
}

fn legend_chip(label: &str, bg: u32, fg: u32) -> Div {
    div()
        .px(px(6.))
        .py(px(2.))
        .rounded(px(3.))
        .bg(h(bg))
        .text_color(h(fg))
        .text_size(px(10.5))
        .child(label.to_string())
}

/// Default "Fit" zoom: enlarge short patterns for readability, shrink wide
/// ones to the viewport width, but never squeeze a tall diagram below half
/// size — in that case its viewport scrolls vertically.
fn fit_scale_for(diagram: &rustgex_core::Diagram, viewport_w: f32, viewport_h: f32) -> f32 {
    let width_fit = (viewport_w / diagram.width.max(1.0)).min(1.65);
    let height_fit = ((viewport_h - 8.0) / diagram.height.max(1.0)).max(0.5);
    width_fit.min(height_fit).clamp(0.12, 1.65)
}

impl RustgexApp {
    fn render_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.language;
        let (width, height, eyebrow, title, subtitle, icon): (
            f32,
            f32,
            String,
            String,
            String,
            &'static str,
        ) = match self.overlay {
            Overlay::Library => (
                920.0,
                676.0,
                lang.choose("EXPLORE", "探索"),
                lang.choose("Pattern Library", "示例库"),
                lang.choose(
                    "Battle-tested expressions with a matching test string. Click one to load it.",
                    "经过实战检验的正则表达式，均配有可匹配的测试字符串。点击即可加载。",
                ),
                "ALL",
            ),
            Overlay::Cheatsheet => (
                940.0,
                724.0,
                lang.choose("REFERENCE", "参考"),
                lang.choose("Regular Expression Cheatsheet", "正则表达式速查表"),
                lang.choose(
                    "A compact reminder of the grammar you can see in the diagram.",
                    "精炼的语法速查，与图示中的结构一一对应。",
                ),
                "§",
            ),
            Overlay::Code => (
                820.0,
                584.0,
                lang.choose("EXPORT", "导出"),
                lang.choose("Code Snippet", "代码片段"),
                lang.choose(
                    "Ready-to-paste code anchored to the black-triangle slider position.",
                    "可直接粘贴的代码，匹配起点锚定到黑三角滑块的位置。",
                ),
                "</>",
            ),
            Overlay::Share => (
                820.0,
                548.0,
                lang.choose("SHARE", "分享"),
                lang.choose("Share Expression", "分享正则"),
                lang.choose(
                    "A self-contained link with pattern, flags, test string and slider position.",
                    "自包含的分享链接，包含正则、标志、测试字符串与滑块位置。",
                ),
                "URL",
            ),
            Overlay::OpenLink => (
                780.0,
                320.0,
                lang.choose("SHARE", "分享"),
                lang.choose("Open Shared Link", "打开分享链接"),
                lang.choose(
                    "Paste the link a friend sent you to restore the expression locally — no terminal needed.",
                    "粘贴朋友发来的链接，在本地还原本条正则——不需要终端。",
                ),
                "URL",
            ),
            Overlay::Shortcuts => (
                710.0,
                558.0,
                lang.choose("KEYBOARD", "键盘"),
                lang.choose("Shortcuts & Gestures", "快捷键与手势"),
                lang.choose(
                    "Everything you need to move between the library, editors and export tools.",
                    "在示例库、编辑器和导出工具之间高效切换所需的全部操作。",
                ),
                "KEY",
            ),
            Overlay::Details => (
                560.0,
                342.0,
                lang.choose("METADATA", "元数据"),
                lang.choose("Edit Details", "编辑详情"),
                lang.choose(
                    "Give this expression a memorable title and a short explanation.",
                    "给这条正则起一个容易辨认的标题，并补充简短说明。",
                ),
                "EDIT",
            ),
            Overlay::About => (
                810.0,
                570.0,
                lang.choose("ABOUT", "关于"),
                lang.choose("About this remake", "关于 Rustgex"),
                lang.choose(
                    "Visual regex debugging, rebuilt as a native desktop workbench.",
                    "把可视化正则调试，重制为原生桌面工作台。",
                ),
                "i",
            ),
            Overlay::None => return div().into_any_element(),
        };
        let avail_h = (f32::from(window.viewport_size().height) - 42.0).max(360.0);
        let avail_w = (f32::from(window.viewport_size().width) - 36.0).max(340.0);
        let card_w = width.min(avail_w);
        let card_h = height.min(avail_h);

        let body: AnyElement = match self.overlay {
            Overlay::Library => self.render_library(cx),
            Overlay::Cheatsheet => self.render_cheatsheet(),
            Overlay::Code => self.render_code(window, cx),
            Overlay::Share => self.render_share(window, cx),
            Overlay::OpenLink => self.render_open_link(window, cx),
            Overlay::Shortcuts => self.render_shortcuts(),
            Overlay::Details => self.render_details(window, cx),
            Overlay::About => self.render_about(),
            Overlay::None => div().into_any_element(),
        };

        let header = div()
            .flex_none()
            .h(px(61.))
            .px(px(20.))
            .flex()
            .items_center()
            .justify_between()
            .bg(h(0xf1f3f5))
            .border_b(px(1.))
            .border_color(h(0xd4dae0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(11.))
                    .child(
                        div()
                            .size(px(34.))
                            .rounded(px(6.))
                            .bg(h(0xe2ebf4))
                            .border_1()
                            .border_color(h(0xc6d6e5))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(h(BLUE_DARK))
                            .text_size(px(if icon.len() > 3 {
                                9.0
                            } else if icon.len() > 1 {
                                10.5
                            } else {
                                17.0
                            }))
                            .font_weight(FontWeight::BOLD)
                            .child(icon),
                    )
                    .child(
                        div()
                            .v_flex()
                            .gap(px(2.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_color(h(0x273543))
                                            .text_size(px(16.5))
                                            .font_weight(FontWeight::BOLD)
                                            .child(title.clone()),
                                    )
                                    .child(
                                        div()
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded(px(3.))
                                            .bg(h(0xdde7f0))
                                            .text_color(h(0x516f8c))
                                            .text_size(px(9.))
                                            .font_weight(FontWeight::BOLD)
                                            .child(eyebrow),
                                    ),
                            )
                            .child(
                                div()
                                    .text_color(h(0x6f7b87))
                                    .text_size(px(11.5))
                                    .child(subtitle.clone()),
                            ),
                    ),
            )
            .child(
                div()
                    .id("overlay-close")
                    .cursor_pointer()
                    .size(px(30.))
                    .rounded(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(h(0x586571))
                    .text_size(px(20.))
                    .hover(|st| st.bg(h(0xe0e5ea)).text_color(h(0x1e2b38)))
                    .child("×")
                    .on_click(cx.listener(|this, _, _window, cx| {
                        this.overlay = Overlay::None;
                        cx.notify();
                    })),
            );

        div()
            .id("overlay-layer")
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .w_full()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("overlay-backdrop")
                    .absolute()
                    .top(px(0.))
                    .left(px(0.))
                    .w_full()
                    .h_full()
                    .occlude()
                    .bg(rgba(0x0d1a2899))
                    .on_click(cx.listener(|this, _, _window, cx| {
                        this.overlay = Overlay::None;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("overlay-card")
                    .relative()
                    .occlude()
                    .v_flex()
                    .w(px(card_w))
                    .h(px(card_h))
                    .rounded(px(8.))
                    .bg(h(WHITE))
                    .border_1()
                    .border_color(h(0x8c9aa8))
                    .shadow_2xl()
                    .overflow_hidden()
                    .child(header)
                    .child(div().flex_1().min_h(px(0.)).child(body)),
            )
            .into_any_element()
    }

    fn render_library(&self, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.language;
        let all = samples();
        let query = self.library_query.trim().to_lowercase();
        let active_category = self.library_category;
        let filtered: Vec<rustgex_core::Sample> = all
            .into_iter()
            .filter(|s| sample_matches_query(s, &query, active_category))
            .collect();

        let categories = [
            (None, lang.text("All", "全部")),
            (Some(Category::Web), Category::Web.localized_name(lang)),
            (Some(Category::Data), Category::Data.localized_name(lang)),
            (
                Some(Category::Numbers),
                Category::Numbers.localized_name(lang),
            ),
            (
                Some(Category::Programming),
                Category::Programming.localized_name(lang),
            ),
            (Some(Category::Dates), Category::Dates.localized_name(lang)),
        ];
        let category_chips: Vec<AnyElement> = categories
            .into_iter()
            .enumerate()
            .map(|(i, (cat, label))| {
                let active = cat == self.library_category;
                div()
                    .id(("category-chip", i))
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(4.))
                    .rounded(px(12.))
                    .border_1()
                    .text_size(px(11.5))
                    .when(active, |s| {
                        s.bg(h(BLUE)).border_color(h(BLUE)).text_color(h(WHITE))
                    })
                    .when(!active, |s| {
                        s.bg(h(0xf7f9fa))
                            .border_color(h(0xd6dde4))
                            .text_color(h(0x50606f))
                            .hover(|st| st.bg(h(0xeaf1f7)))
                    })
                    .child(label)
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.library_category = cat;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();

        let cards: Vec<AnyElement> = filtered
            .into_iter()
            .enumerate()
            .map(|(i, sample)| {
                let pattern_preview = sample.pattern.lines().next().unwrap_or("").to_string();
                let title = sample.localized_title(lang);
                let description = sample.localized_description(lang);
                let category = sample.category.localized_name(lang);
                let flavor = sample.flavor;
                let flags = sample.flags_text();
                div()
                    .id(("library-card", i))
                    .cursor_pointer()
                    .w_full()
                    .p(px(10.))
                    .rounded(px(5.))
                    .bg(h(0xfbfcfd))
                    .border_1()
                    .border_color(h(0xdde3e8))
                    .hover(|st| st.bg(h(0xf2f7fb)).border_color(h(0xa8bfd3)))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .v_flex()
                            .gap(px(3.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(7.))
                                    .child(
                                        div()
                                            .text_color(h(0x243544))
                                            .text_size(px(13.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .px(px(5.))
                                            .py(px(1.))
                                            .rounded(px(3.))
                                            .bg(h(0xeef2f5))
                                            .text_color(h(0x6e7e8c))
                                            .text_size(px(9.5))
                                            .child(category),
                                    )
                                    .child(
                                        div()
                                            .px(px(5.))
                                            .py(px(1.))
                                            .rounded(px(3.))
                                            .bg(h(match flavor {
                                                Flavor::JavaScript => 0xfbf0c8,
                                                Flavor::Python => 0xdcebf7,
                                                Flavor::Pcre => 0xdcebd9,
                                            }))
                                            .text_color(h(0x2e4b64))
                                            .text_size(px(9.5))
                                            .child(if flags.is_empty() {
                                                flavor.name().to_string()
                                            } else {
                                                format!("{} · {flags}", flavor.name())
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .text_color(h(0x677582))
                                    .text_size(px(11.5))
                                    .child(description),
                            )
                            .child(
                                div()
                                    .mt(px(2.))
                                    .text_color(h(0x405870))
                                    .font_family("Consolas")
                                    .text_size(px(11.))
                                    .child(pattern_preview),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .px(px(9.))
                            .py(px(5.))
                            .rounded(px(4.))
                            .bg(h(0xe7f0f8))
                            .text_color(h(BLUE_LINK))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(lang.text("Load →", "加载 →")),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.apply_sample(&sample, window, cx)
                    }))
                    .into_any_element()
            })
            .collect();

        div()
            .v_flex()
            .size_full()
            .gap(px(10.))
            .p(px(16.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .flex_none()
                    .child(
                        div()
                            .flex_1()
                            .h(px(34.))
                            .px(px(10.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(h(0x9caebe))
                            .bg(h(WHITE))
                            .flex()
                            .items_center()
                            .font_family("Segoe UI")
                            .text_size(px(13.))
                            .child(Input::new(&self.library_search).appearance(false).w_full().text_size(px(13.))),
                    )
                    .child(
                        div()
                            .text_color(h(0x77838e))
                            .text_size(px(11.5))
                            .flex_none()
                            .child(lang.choose(
                                format!("{} of 18 expressions", self.library_count_filtered()),
                                format!("{} / 18 个示例", self.library_count_filtered()),
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .flex_none()
                    .children(category_chips),
            )
            .child(
                div()
                    .id("library-list")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .pr(px(5.))
                    .child(div().v_flex().gap(px(7.)).children(cards)),
            )
            .child(
                div()
                    .flex_none()
                    .pt(px(6.))
                    .border_t(px(1.))
                    .border_color(h(0xe4e8ec))
                    .text_color(h(0x7d8791))
                    .text_size(px(11.))
                    .child(lang.text(
                        "Tip: edit any loaded example — the diagram, match highlights and auto-save follow your changes.",
                        "提示：加载示例后可以直接编辑——图示、匹配高亮和自动保存都会实时跟随你的修改。",
                    )),
            )
            .into_any_element()
    }

    fn library_count_filtered(&self) -> usize {
        let query = self.library_query.trim().to_lowercase();
        let active = self.library_category;
        samples()
            .iter()
            .filter(|s| sample_matches_query(s, &query, active))
            .count()
    }

    fn render_cheatsheet(&self) -> AnyElement {
        let lang = self.language;
        let sections: &[CheatSection] = cheatsheet(self.flavor);
        let cards: Vec<AnyElement> = sections
            .iter()
            .map(|section| {
                let items: Vec<AnyElement> = section
                    .items
                    .iter()
                    .map(|item| {
                        div()
                            .flex()
                            .items_start()
                            .gap(px(8.))
                            .child(
                                div()
                                    .w(px(118.))
                                    .flex_none()
                                    .px(px(6.))
                                    .py(px(3.))
                                    .rounded(px(3.))
                                    .bg(h(0xf0f4f7))
                                    .text_color(h(0x275d8e))
                                    .font_family("Consolas")
                                    .text_size(px(11.5))
                                    .child(item.syntax),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .pt(px(1.))
                                    .text_color(h(0x3c4956))
                                    .text_size(px(11.5))
                                    .child(item.localized_meaning(lang)),
                            )
                            .into_any_element()
                    })
                    .collect();
                div()
                    .w(px(438.))
                    .v_flex()
                    .gap(px(8.))
                    .p(px(12.))
                    .rounded(px(5.))
                    .bg(h(0xfbfcfd))
                    .border_1()
                    .border_color(h(0xdbe2e8))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pb(px(6.))
                            .border_b(px(1.))
                            .border_color(h(0xe6eaee))
                            .child(
                                div()
                                    .text_color(h(0x263747))
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(section.localized_title(lang)),
                            )
                            .child(
                                div()
                                    .text_color(h(0x89949f))
                                    .text_size(px(10.5))
                                    .child(section.localized_subtitle(lang)),
                            ),
                    )
                    .child(div().v_flex().gap(px(5.)).children(items))
                    .into_any_element()
            })
            .collect();

        div()
            .v_flex()
            .size_full()
            .gap(px(9.))
            .p(px(16.))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_color(h(0x5d6b78))
                            .text_size(px(12.))
                            .child(lang.text("Showing syntax for:", "当前语法风格：")),
                    )
                    .child(
                        div()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded(px(10.))
                            .bg(h(0xe4eef7))
                            .text_color(h(BLUE_DARK))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.flavor.name()),
                    )
                    .child(
                        div()
                            .text_color(h(0x7d8791))
                            .text_size(px(11.5))
                            .child(lang.text(
                            "Flags shown here are the ones the tester supports for this flavour.",
                            "此处列出的标志是测试器对当前风味支持的标志。",
                        )),
                    ),
            )
            .child(
                div()
                    .id("cheatsheet-list")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .pr(px(4.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .gap(px(12.))
                            .children(cards),
                    ),
            )
            .into_any_element()
    }

    fn render_code(&self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.language;
        let snippet = self_snippet(self);
        let lines: Vec<AnyElement> = snippet
            .lines()
            .map(|line| {
                div()
                    .min_h(px(19.))
                    .child(if line.is_empty() {
                        " ".to_string()
                    } else {
                        line.to_string()
                    })
                    .into_any_element()
            })
            .collect();
        div()
            .v_flex()
            .size_full()
            .gap(px(10.))
            .p(px(16.))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .child(
                                div()
                                    .text_color(h(0x52616f))
                                    .text_size(px(12.))
                                    .child(lang.text("Language", "语言")),
                            )
                            .child(
                                div()
                                    .px(px(8.))
                                    .py(px(3.))
                                    .rounded(px(3.))
                                    .bg(h(0xe7f0f8))
                                    .text_color(h(BLUE_DARK))
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(match self.flavor {
                                        Flavor::JavaScript => lang.text(
                                            "JavaScript (sticky RegExp)",
                                            "JavaScript（sticky RegExp）",
                                        ),
                                        Flavor::Python => lang.text("Python 3 (re)", "Python 3（re）"),
                                        Flavor::Pcre => {
                                            lang.text("PCRE (PHP preg_match)", "PCRE（PHP preg_match）")
                                        }
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .child(
                                div()
                                    .id("code-export-svg")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(h(0xc5d0da))
                                    .bg(h(WHITE))
                                    .text_color(h(0x445c73))
                                    .text_size(px(11.5))
                                    .hover(|st| st.bg(h(HOVER)))
                                    .child(lang.text("Export SVG…", "导出 SVG…"))
                                    .on_click(cx.listener(|this, _, window, cx| this.export_svg(window, cx))),
                            )
                            .child(
                                div()
                                    .id("code-copy")
                                    .cursor_pointer()
                                    .px(px(12.))
                                    .py(px(5.))
                                    .rounded(px(4.))
                                    .bg(h(BLUE))
                                    .text_color(h(WHITE))
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .hover(|st| st.bg(h(BLUE_DARK)))
                                    .child(lang.text("Copy snippet", "复制代码片段"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let snippet = self_snippet(this);
                                        let message = this
                                            .language
                                            .text("Copied code snippet", "已复制代码片段");
                                        this.copy(snippet, message, window, cx);
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .id("code-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .overflow_y_scroll()
                    .rounded(px(5.))
                    .bg(h(0x1e2935))
                    .border_1()
                    .border_color(h(0x111a23))
                    .p(px(14.))
                    .font_family("Consolas")
                    .text_color(h(0xe7edf3))
                    .text_size(px(12.5))
                    .child(div().v_flex().children(lines)),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(h(0x74808c))
                    .text_size(px(11.))
                    .child(lang.text(
                        "The snippet starts matching at the slider position. Group captures are available in the language's standard match object.",
                        "代码片段从滑块所在位置开始匹配；捕获组可从对应语言的标准匹配对象中获取。",
                    )),
            )
            .into_any_element()
    }

    fn render_share(&self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.language;
        let doc = self.document();
        let link = doc.share_link();
        let flags = doc
            .flags
            .enabled_chars(doc.flavor)
            .into_iter()
            .collect::<String>();
        let summary = if lang.is_chinese() {
            format!(
                "{}  ·  {}  ·  标志：{}  ·  起点：{}",
                doc.title,
                doc.flavor.name(),
                flags.if_empty("无"),
                doc.start_at
            )
        } else {
            format!(
                "{}  ·  {}  ·  {} flags  ·  start {}",
                doc.title,
                doc.flavor.name(),
                flags.if_empty("no"),
                doc.start_at
            )
        };
        div()
            .v_flex()
            .size_full()
            .gap(px(10.))
            .p(px(16.))
            .child(
                div()
                    .text_color(h(0x4d5c6a))
                    .text_size(px(12.))
                    .child(lang.text(
                        "Copy this link and send it. The recipient can open it in Rustgex with Open link (Ctrl+Shift+O): paste it or use Paste & open. No terminal is needed. Everything is encoded in the link; nothing is uploaded.",
                        "复制此链接发给对方；对方在 Rustgex 点击顶部「打开链接」（Ctrl+Shift+O），粘贴即可还原，也可以一键从剪贴板粘贴并打开，无需终端。所有内容都编码在链接里，不会上传到任何服务器。",
                    )),
            )
            .child(
                div()
                    .flex_none()
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(4.))
                    .bg(h(0xf3f6f8))
                    .border_1()
                    .border_color(h(0xdce3e9))
                    .text_color(h(0x4e6276))
                    .font_family("Consolas")
                    .text_size(px(11.))
                    .child(summary),
            )
            .child(
                div()
                    .id("share-link-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .p(px(11.))
                    .rounded(px(4.))
                    .bg(h(0xf7f9fb))
                    .border_1()
                    .border_color(h(0xb8c6d3))
                    .font_family("Consolas")
                    .text_color(h(0x254b6d))
                    .text_size(px(11.5))
                    .child(link.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .child(
                                div()
                                    .id("share-copy-link")
                                    .cursor_pointer()
                                    .px(px(12.))
                                    .py(px(6.))
                                    .rounded(px(4.))
                                    .bg(h(BLUE))
                                    .text_color(h(WHITE))
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .hover(|st| st.bg(h(BLUE_DARK)))
                                    .child(lang.text("Copy share link", "复制分享链接"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let link = this.document().share_link();
                                        let message =
                                            this.language.text("Copied share link", "已复制分享链接");
                                        this.copy(link, message, window, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("share-copy-pattern")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(6.))
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(h(0xc4d0da))
                                    .text_color(h(0x40586f))
                                    .text_size(px(12.))
                                    .hover(|st| st.bg(h(HOVER)))
                                    .child(lang.text("Copy pattern", "复制正则"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let pattern = this.pattern.clone();
                                        let message =
                                            this.language.text("Copied pattern", "已复制正则");
                                        this.copy(pattern, message, window, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("share-export-svg")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(6.))
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(h(0xc4d0da))
                                    .text_color(h(0x40586f))
                                    .text_size(px(12.))
                                    .hover(|st| st.bg(h(HOVER)))
                                    .child(lang.text("Export SVG…", "导出 SVG…"))
                                    .on_click(cx.listener(|this, _, window, cx| this.export_svg(window, cx))),
                            ),
                    )
                    .child(
                        div()
                            .text_color(h(0x85909a))
                            .text_size(px(10.5))
                            .child(lang.choose(
                                format!("{} characters", link.chars().count()),
                                format!("{} 个字符", link.chars().count()),
                            )),
                    ),
            )
            .into_any_element()
    }

    fn render_open_link(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.language;
        let error = self.link_error.clone();
        div()
            .v_flex()
            .size_full()
            .gap(px(9.))
            .p(px(16.))
            .child(
                div()
                    .text_color(h(0x40515f))
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(lang.text("Share link or command", "分享链接或命令")),
            )
            .child(
                div()
                    .h(px(38.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .rounded(px(4.))
                    .bg(h(WHITE))
                    .border_1()
                    .border_color(if error.is_some() {
                        h(DANGER)
                    } else {
                        h(0x98acbe)
                    })
                    .child(
                        Input::new(&self.link_input)
                            .appearance(false)
                            .w_full()
                            .text_size(px(12.5)),
                    ),
            )
            .child(
                div()
                    .text_color(h(0x69737e))
                    .text_size(px(11.5))
                    .child(lang.text(
                        "Paste a rustgex://open?d=… link, an old rustgex --open command, or the whole message a friend sent. The link is decoded locally; nothing is downloaded.",
                        "粘贴 rustgex://open?d=… 链接、旧版 rustgex --open 命令，或对方发来的整段消息均可。链接只在本地解码，不会下载任何内容。",
                    )),
            )
            .when_some(error, |this, err| {
                this.child(div().text_color(h(DANGER)).text_size(px(11.5)).child(err))
            })
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt(px(8.))
                    .border_t(px(1.))
                    .border_color(h(0xe4e8ec))
                    .child(
                        div()
                            .text_color(h(0x85909a))
                            .text_size(px(11.))
                            .child(lang.text(
                                "Press Enter to open; Esc closes",
                                "按 Enter 直接打开；Esc 关闭",
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .child(
                                div()
                                    .id("open-link-cancel")
                                    .cursor_pointer()
                                    .px(px(11.))
                                    .py(px(6.))
                                    .rounded(px(4.))
                                    .text_color(h(0x536575))
                                    .text_size(px(12.))
                                    .hover(|st| st.bg(h(HOVER)))
                                    .child(lang.text("Cancel", "取消"))
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.overlay = Overlay::None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("open-link-paste")
                                    .cursor_pointer()
                                    .px(px(11.))
                                    .py(px(6.))
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(h(0xc4d0da))
                                    .text_color(h(0x40586f))
                                    .text_size(px(12.))
                                    .hover(|st| st.bg(h(HOVER)))
                                    .child(lang.text("Paste & open", "粘贴并打开"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let Some(text) = cx
                                            .read_from_clipboard()
                                            .and_then(|item| item.text())
                                        else {
                                            this.link_error = Some(
                                                this.language
                                                    .text(
                                                        "The clipboard does not contain text.",
                                                        "剪贴板里没有文本。",
                                                    )
                                                    .to_string(),
                                            );
                                            cx.notify();
                                            return;
                                        };
                                        this.link_input.update(cx, |input, cx| {
                                            input.set_value(text.clone(), window, cx)
                                        });
                                        this.open_shared_link_text(&text, window, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("open-link-submit")
                                    .cursor_pointer()
                                    .px(px(13.))
                                    .py(px(6.))
                                    .rounded(px(4.))
                                    .bg(h(BLUE))
                                    .text_color(h(WHITE))
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .hover(|st| st.bg(h(BLUE_DARK)))
                                    .child(lang.text("Open", "打开"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let text = this.link_input.read(cx).value().to_string();
                                        this.open_shared_link_text(&text, window, cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_shortcuts(&self) -> AnyElement {
        let lang = self.language;
        let rows = [
            (
                "Ctrl + S",
                lang.text(
                    "Save the current expression as a .rustgex document",
                    "将当前正则保存为 .rustgex 文档",
                ),
            ),
            (
                "Ctrl + O",
                lang.text(
                    "Open a .rustgex document from disk",
                    "从磁盘打开 .rustgex 文档",
                ),
            ),
            (
                "Ctrl + Shift + O",
                lang.text("Open a shared regex link", "打开分享的正则链接"),
            ),
            (
                "Ctrl + L",
                lang.text("Open the pattern library", "打开示例库"),
            ),
            (
                "F1 / Ctrl + Alt + H",
                lang.text("Open the regex cheatsheet", "打开正则速查表"),
            ),
            (
                "Ctrl + Shift + C",
                lang.text(
                    "Copy the code snippet (when no text editor has focus)",
                    "复制代码片段（文本编辑器未占用该组合键时）",
                ),
            ),
            ("Esc", lang.text("Close the current dialog", "关闭当前弹层")),
            (
                lang.text("Drag slider", "拖动滑块"),
                lang.text("Move the match start position", "改变匹配起点位置"),
            ),
            (
                lang.text("Click Visual / Text", "点击“图示” / “文本”"),
                lang.text(
                    "Switch between the diagram and the AST outline",
                    "在轨道图与 AST 大纲之间切换",
                ),
            ),
            (
                lang.text("Drag or scroll", "拖动或滚动"),
                lang.text(
                    "Pan a large diagram inside its viewport",
                    "在图视口内平移查看较大的图示",
                ),
            ),
        ];
        let items: Vec<AnyElement> = rows
            .into_iter()
            .enumerate()
            .map(|(i, (keys, meaning))| {
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .py(px(8.))
                    .when(i > 0, |s| s.border_t(px(1.)).border_color(h(0xe7ebee)))
                    .child(
                        div()
                            .w(px(152.))
                            .flex_none()
                            .px(px(8.))
                            .py(px(4.))
                            .rounded(px(4.))
                            .bg(h(0xf0f3f6))
                            .border_1()
                            .border_color(h(0xd5dce3))
                            .text_color(h(0x2e4e6e))
                            .font_family("Consolas")
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(keys),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_color(h(0x455563))
                            .text_size(px(12.))
                            .child(meaning),
                    )
                    .into_any_element()
            })
            .collect();
        div()
            .v_flex()
            .size_full()
            .gap(px(8.))
            .p(px(16.))
            .child(
                div()
                    .flex_none()
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(4.))
                    .bg(h(0xf3f7fa))
                    .border_1()
                    .border_color(h(0xdbe4ec))
                    .text_color(h(0x516779))
                    .text_size(px(11.5))
                    .child(lang.text(
                        "Save, Open, Library and Cheatsheet shortcuts are global and work while an editor has focus. Ctrl+Shift+C is reserved for the text editor when it is focused.",
                        "保存、打开、示例库和速查表的快捷键是全局快捷键，在编辑器获得焦点时同样可用；Ctrl+Shift+C 在文本编辑器获得焦点时留给编辑器本身。",
                    )),
            )
            .child(div().id("shortcuts-scroll").flex_1().min_h(px(0.)).overflow_y_scroll().child(div().v_flex().children(items)))
            .into_any_element()
    }

    fn render_details(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let lang = self.language;
        div()
            .v_flex()
            .size_full()
            .gap(px(9.))
            .p(px(18.))
            .child(
                div()
                    .v_flex()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_color(h(0x40515f))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(lang.text("Title", "标题")),
                    )
                    .child(
                        div()
                            .h(px(34.))
                            .px(px(9.))
                            .flex()
                            .items_center()
                            .rounded(px(4.))
                            .bg(h(WHITE))
                            .border_1()
                            .border_color(h(0x98acbe))
                            .child(
                                Input::new(&self.title_input)
                                    .appearance(false)
                                    .w_full()
                                    .text_size(px(13.)),
                            ),
                    ),
            )
            .child(
                div()
                    .v_flex()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_color(h(0x40515f))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(lang.text("Description", "说明")),
                    )
                    .child(
                        div()
                            .h(px(34.))
                            .px(px(9.))
                            .flex()
                            .items_center()
                            .rounded(px(4.))
                            .bg(h(WHITE))
                            .border_1()
                            .border_color(h(0x98acbe))
                            .child(
                                Input::new(&self.desc_input)
                                    .appearance(false)
                                    .w_full()
                                    .text_size(px(13.)),
                            ),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt(px(8.))
                    .border_t(px(1.))
                    .border_color(h(0xe4e8ec))
                    .child(
                        div()
                            .text_color(h(0x85909a))
                            .text_size(px(11.))
                            .child(lang.text(
                                "Saved automatically with the expression.",
                                "随正则一起自动保存。",
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .child(
                                div()
                                    .id("details-cancel")
                                    .cursor_pointer()
                                    .px(px(11.))
                                    .py(px(6.))
                                    .rounded(px(4.))
                                    .text_color(h(0x536575))
                                    .text_size(px(12.))
                                    .hover(|st| st.bg(h(HOVER)))
                                    .child(lang.text("Cancel", "取消"))
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.overlay = Overlay::None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("details-save")
                                    .cursor_pointer()
                                    .px(px(13.))
                                    .py(px(6.))
                                    .rounded(px(4.))
                                    .bg(h(BLUE))
                                    .text_color(h(WHITE))
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .hover(|st| st.bg(h(BLUE_DARK)))
                                    .child(lang.text("Save details", "保存详情"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let lang = this.language;
                                        let mut title =
                                            this.title_input.read(cx).value().to_string();
                                        let mut description =
                                            this.desc_input.read(cx).value().to_string();
                                        if title.trim().is_empty() {
                                            title = lang
                                                .text(SENTINEL_TITLE_EN, SENTINEL_TITLE_ZH)
                                                .to_string();
                                        }
                                        if description.trim().is_empty() {
                                            description = lang
                                                .text(SENTINEL_DESC_EN, SENTINEL_DESC_ZH)
                                                .to_string();
                                        }
                                        this.title = title.trim().to_string();
                                        this.description = description.trim().to_string();
                                        this.sample_id = None;
                                        this.overlay = Overlay::None;
                                        this.recompute(cx);
                                        this.show_toast(
                                            lang.text("Details updated", "详情已更新"),
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_about(&self) -> AnyElement {
        let lang = self.language;
        let feature = |number: &'static str, title: String, body: String| {
            div()
                .flex()
                .items_start()
                .gap(px(10.))
                .child(
                    div()
                        .size(px(22.))
                        .flex_none()
                        .rounded(px(11.))
                        .bg(h(0xe7eff6))
                        .text_color(h(BLUE_DARK))
                        .font_family("Consolas")
                        .text_size(px(11.))
                        .font_weight(FontWeight::BOLD)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(number),
                )
                .child(
                    div()
                        .v_flex()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(2.))
                        .child(
                            div()
                                .text_color(h(0x273b4d))
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_color(h(0x5e6e7c))
                                .text_size(px(11.5))
                                .child(body),
                        ),
                )
                .into_any_element()
        };
        div()
            .id("about-scroll")
            .v_flex()
            .size_full()
            .gap(px(11.))
            .p(px(18.))
            .overflow_y_scroll()
            .child(
                div()
                    .text_color(h(0x3e5060))
                    .text_size(px(12.5))
                    .child(lang.text(
                        "Debuggex made regular expressions visible: a diagram you can read from start to accept, with a slider that tests an expression exactly where you point it. This project recreates that loop as a native desktop app with Rust and GPUI Kit.",
                        "Debuggex 让正则表达式变得直观可见：一张可以从起点一路读到终点的轨道图，加上一个能精确指定匹配起点的滑块。本项目用 Rust 与 GPUI Kit 将这套工作流重制为原生桌面应用。",
                    )),
            )
            .child(
                div()
                    .flex_none()
                    .v_flex()
                    .gap(px(9.))
                    .p(px(12.))
                    .rounded(px(5.))
                    .bg(h(0xf6f9fb))
                    .border_1()
                    .border_color(h(0xdbe4ec))
                    .child(feature(
                        "01",
                        lang.choose("Railroad-style visualization", "轨道式可视化"),
                        lang.choose(
                            "Literals, classes, anchors, groups, lookaround, alternation, greedy / lazy / possessive quantifiers and backreferences are laid out as a readable rail diagram.",
                            "字面量、字符类、锚点、分组、环视、分支，以及贪婪、惰性、占有量词和反向引用，都会排布成清晰易读的轨道图。",
                        ),
                    ))
                    .child(feature(
                        "02",
                        lang.choose("Anchored matching at the slider", "从滑块位置开始匹配"),
                        lang.choose(
                            "The tester checks for a match beginning at the selected character. Capture groups get their own colours in the preview strip and in the diagram legend.",
                            "测试器只检查从所选字符开始的匹配。每个捕获组在预览条、图例和图示中都有专属颜色。",
                        ),
                    ))
                    .child(feature(
                        "03",
                        lang.choose("Three flavours, honest scope", "三种风味，如实说明"),
                        lang.choose(
                            "JavaScript runs on regress (ECMAScript syntax). Python and PCRE share fancy-regex, a Rust engine with lookaround and backreferences — not bindings to CPython or PCRE2, so rare dialect-only features may differ.",
                            "JavaScript 由 regress（ECMAScript 语法）驱动；Python 与 PCRE 共用 fancy-regex——一个支持环视和反向引用的 Rust 引擎，并非 CPython 或 PCRE2 的绑定。极少数方言专属特性可能存在差异。",
                        ),
                    ))
                    .child(feature(
                        "04",
                        lang.choose("Local-first workflow", "本地优先的工作流"),
                        lang.choose(
                            "Library, cheatsheet, code snippets, share links, SVG export, .rustgex files and session auto-save all work without an account or network connection.",
                            "示例库、速查表、代码片段、分享链接、SVG 导出、.rustgex 文档与会话自动保存，全部无需账号或网络连接。",
                        ),
                    )),
            )
            .child(
                div()
                    .text_color(h(0x71808d))
                    .text_size(px(11.))
                    .child(lang.text(
                        "Built with Rust 2024 · gpui-kit 1.1 (GPUI + GPUI Component) · resvg · regress · fancy-regex. Original Debuggex © its authors; this is an independent native remake for learning and everyday regex work.",
                        "技术栈：Rust 2024 · gpui-kit 1.1（GPUI + GPUI Component）· resvg · regress · fancy-regex。原版 Debuggex 版权归其作者所有；本项目是独立原生重制，用于学习与日常正则调试。",
                    )),
            )
            .into_any_element()
    }
}

trait StringIfEmpty {
    fn if_empty(self, fallback: &str) -> String;
}
impl StringIfEmpty for String {
    fn if_empty(self, fallback: &str) -> String {
        if self.is_empty() {
            fallback.to_string()
        } else {
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Category, Document, Language, detect_sample, localize_sentinel_description,
        localize_sentinel_title, sample_matches_query, samples, slider_value_at,
    };

    #[test]
    fn sample_detection_survives_language_switches() {
        let default_doc = Document::default();
        let sample = detect_sample(&default_doc).expect("default ISO date sample");
        assert_eq!(sample.id, "date");

        let translated_doc = Document {
            title: sample.title_zh.to_string(),
            description: sample.description_zh.to_string(),
            ..Document::default()
        };
        assert_eq!(detect_sample(&translated_doc).unwrap().id, "date");

        let custom_doc = Document {
            title: "My custom release date".to_string(),
            ..Document::default()
        };
        assert!(detect_sample(&custom_doc).is_none());
    }

    #[test]
    fn sentinel_metadata_localizes_both_ways() {
        assert_eq!(
            localize_sentinel_title("Untitled Regex".to_string(), Language::Chinese),
            "未命名正则"
        );
        assert_eq!(
            localize_sentinel_title("未命名正则".to_string(), Language::English),
            "Untitled Regex"
        );
        assert_eq!(
            localize_sentinel_description("No description".to_string(), Language::Chinese),
            "暂无说明"
        );
        assert_eq!(
            localize_sentinel_description("我的自定义说明".to_string(), Language::English),
            "我的自定义说明"
        );
    }

    #[test]
    fn library_search_accepts_english_chinese_and_categories() {
        let list = samples();
        let date = list.iter().find(|s| s.id == "date").unwrap();
        assert!(sample_matches_query(date, "日期", None));
        assert!(sample_matches_query(date, "date", None));
        assert!(sample_matches_query(date, "iso 日期", None));
        assert!(sample_matches_query(date, "", Some(Category::Dates)));
        assert!(!sample_matches_query(date, "", Some(Category::Web)));
        assert!(!sample_matches_query(date, "email", None));
    }

    #[test]
    fn slider_pointer_maps_to_clamped_character_positions() {
        assert_eq!(slider_value_at(0.0, 0.0, 220.0, 5), 0);
        assert_eq!(slider_value_at(24.0, 0.0, 220.0, 5), 0);
        assert_eq!(slider_value_at(58.4, 0.0, 220.0, 5), 1);
        assert_eq!(slider_value_at(92.8, 0.0, 220.0, 5), 2);
        assert_eq!(slider_value_at(127.2, 0.0, 220.0, 5), 3);
        assert_eq!(slider_value_at(161.6, 0.0, 220.0, 5), 4);
        assert_eq!(slider_value_at(196.0, 0.0, 220.0, 5), 5);
        assert_eq!(slider_value_at(500.0, 0.0, 220.0, 5), 5);
        assert_eq!(slider_value_at(-50.0, 0.0, 220.0, 5), 0);
        assert_eq!(slider_value_at(50.0, 0.0, 220.0, 0), 0);
    }
}
