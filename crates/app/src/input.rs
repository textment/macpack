//! 한 줄 텍스트 입력란. gpui 0.2.2 에 입력 위젯이 없어 gpui 의 examples/input.rs 를 줄여 옮겼다.
//! EntityInputHandler 를 구현해 한글 등 IME 조합 입력이 된다. 내용이 바뀌면 `Changed`, Enter 는 `Submit` 이벤트.
//! `masked()` 면 암호 입력란: 글자를 '•' 로 그리고 복사·잘라내기를 막는다.

use crate::theme;
use gpui::{
    actions, div, fill, point, prelude::*, px, relative, size, App, Bounds, ClipboardItem, Context, CursorStyle,
    ElementId, ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable,
    GlobalElementId, KeyBinding, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad,
    Pixels, Point, ShapedLine, SharedString, Style, TextRun, UTF16Selection, UnderlineStyle, Window,
};
use std::ops::Range;

actions!(text_input, [Backspace, Delete, Left, Right, SelectLeft, SelectRight, SelectAll, Home, End, Paste, Cut, Copy, Enter]);

const CTX: &str = "TextInput";

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, Some(CTX)),
        KeyBinding::new("delete", Delete, Some(CTX)),
        KeyBinding::new("left", Left, Some(CTX)),
        KeyBinding::new("right", Right, Some(CTX)),
        KeyBinding::new("shift-left", SelectLeft, Some(CTX)),
        KeyBinding::new("shift-right", SelectRight, Some(CTX)),
        KeyBinding::new("cmd-a", SelectAll, Some(CTX)),
        KeyBinding::new("cmd-v", Paste, Some(CTX)),
        KeyBinding::new("cmd-c", Copy, Some(CTX)),
        KeyBinding::new("cmd-x", Cut, Some(CTX)),
        KeyBinding::new("home", Home, Some(CTX)),
        KeyBinding::new("end", End, Some(CTX)),
        KeyBinding::new("cmd-left", Home, Some(CTX)),
        KeyBinding::new("cmd-right", End, Some(CTX)),
        KeyBinding::new("enter", Enter, Some(CTX)),
    ]);
}

pub struct Changed;
pub struct Submit;

/// 가림 모드에서 글자 하나를 대신 그리는 문자
const MASK: &str = "•";

pub struct TextInput {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    is_selecting: bool,
    masked: bool,
}

impl EventEmitter<Changed> for TextInput {}
impl EventEmitter<Submit> for TextInput {}

impl TextInput {
    pub fn new(content: &str, placeholder: &str, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle().tab_stop(true), // Tab 순서는 그려진 순서 (main.rs 의 FocusNext)
            content: content.to_string().into(),
            placeholder: placeholder.to_string().into(),
            selected_range: content.len()..content.len(),
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            is_selecting: false,
            masked: false,
        }
    }

    pub fn masked(mut self) -> Self {
        self.masked = true;
        self
    }

    pub fn text(&self) -> &str {
        &self.content
    }

    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        let to = if self.selected_range.is_empty() { self.prev(self.cursor()) } else { self.selected_range.start };
        self.move_to(to, cx);
    }
    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        let to = if self.selected_range.is_empty() { self.next(self.selected_range.end) } else { self.selected_range.end };
        self.move_to(to, cx);
    }
    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.prev(self.cursor()), cx);
    }
    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next(self.cursor()), cx);
    }
    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
        self.select_to(self.content.len(), cx)
    }
    fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
    }
    fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), cx);
    }
    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.prev(self.cursor()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }
    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.next(self.cursor()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }
    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_text_in_range(None, &text.replace(['\n', '\r', '\t'], " "), window, cx);
        }
    }
    fn enter(&mut self, _: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(Submit);
    }
    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.masked && !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.content[self.selected_range.clone()].to_string()));
        }
    }
    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.masked && !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.content[self.selected_range.clone()].to_string()));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    fn on_mouse_down(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        window.focus(&self.focus_handle);
        self.is_selecting = true;
        let i = self.index_for_mouse(ev.position);
        if ev.click_count >= 3 {
            self.move_to(0, cx);
            return self.select_to(self.content.len(), cx);
        }
        if ev.click_count == 2 && !self.masked {
            let (a, b) = word_at(&self.content, i);
            self.move_to(a, cx);
            return self.select_to(b, cx);
        }
        if ev.modifiers.shift {
            self.select_to(i, cx);
        } else {
            self.move_to(i, cx)
        }
    }
    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }
    fn on_mouse_move(&mut self, ev: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse(ev.position), cx);
        }
    }

    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        cx.notify()
    }
    fn cursor(&self) -> usize {
        if self.selection_reversed { self.selected_range.start } else { self.selected_range.end }
    }
    fn index_for_mouse(&self, pos: Point<Pixels>) -> usize {
        let (Some(b), Some(line)) = (self.last_bounds.as_ref(), self.last_layout.as_ref()) else { return 0 };
        if self.content.is_empty() || pos.y < b.top() {
            return 0;
        }
        if pos.y > b.bottom() {
            return self.content.len();
        }
        self.from_disp(line.closest_index_for_x(pos.x - b.left()))
    }
    /// 내용의 바이트 위치 → 그려진 글의 바이트 위치 (가림 모드면 글자마다 MASK 하나)
    fn to_disp(&self, i: usize) -> usize {
        if self.masked { masked_pos(&self.content, i) } else { i }
    }
    fn from_disp(&self, i: usize) -> usize {
        if self.masked { content_pos(&self.content, i) } else { i }
    }
    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        cx.notify()
    }
    // ponytail: 문자(char) 단위 이동. 한글 완성형은 한 글자라 충분, 이모지 조합 등은 grapheme 이 필요.
    fn prev(&self, offset: usize) -> usize {
        self.content[..offset].char_indices().last().map_or(0, |(i, _)| i)
    }
    fn next(&self, offset: usize) -> usize {
        self.content[offset..].chars().next().map_or(offset, |c| offset + c.len_utf8())
    }
    fn from_utf16(&self, offset: usize) -> usize {
        utf16_to_utf8(&self.content, offset)
    }
    fn to_utf16(&self, offset: usize) -> usize {
        self.content[..offset].chars().map(char::len_utf16).sum()
    }
    fn range_to_utf16(&self, r: &Range<usize>) -> Range<usize> {
        self.to_utf16(r.start)..self.to_utf16(r.end)
    }
    fn range_from_utf16(&self, r: &Range<usize>) -> Range<usize> {
        self.from_utf16(r.start)..self.from_utf16(r.end)
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(&mut self, r: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let range = self.range_from_utf16(&r);
        actual.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.range_to_utf16(&self.selected_range), reversed: self.selection_reversed })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked_range.as_ref().map(|r| self.range_to_utf16(r))
    }
    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked_range = None;
    }
    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, new: &str, _: &mut Window, cx: &mut Context<Self>) {
        let range = r.as_ref().map(|r| self.range_from_utf16(r)).or(self.marked_range.clone()).unwrap_or(self.selected_range.clone());
        self.content = (self.content[..range.start].to_owned() + new + &self.content[range.end..]).into();
        self.selected_range = range.start + new.len()..range.start + new.len();
        self.marked_range.take();
        cx.emit(Changed);
        cx.notify();
    }
    fn replace_and_mark_text_in_range(&mut self, r: Option<Range<usize>>, new: &str, new_sel: Option<Range<usize>>,
                                      _: &mut Window, cx: &mut Context<Self>) {
        let range = r.as_ref().map(|r| self.range_from_utf16(r)).or(self.marked_range.clone()).unwrap_or(self.selected_range.clone());
        self.content = (self.content[..range.start].to_owned() + new + &self.content[range.end..]).into();
        self.marked_range = (!new.is_empty()).then(|| range.start..range.start + new.len());
        // new_sel 은 조합 중인 글자(new) 안의 UTF-16 위치 (gpui 예제는 끝을 range.end 기준으로 더해 넘쳤다)
        self.selected_range = new_sel
            .map(|n| range.start + utf16_to_utf8(new, n.start)..range.start + utf16_to_utf8(new, n.end))
            .unwrap_or_else(|| range.start + new.len()..range.start + new.len());
        cx.notify();
    }
    fn bounds_for_range(&mut self, r: Range<usize>, b: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let line = self.last_layout.as_ref()?;
        let range = self.range_from_utf16(&r);
        Some(Bounds::from_corners(
            point(b.left() + line.x_for_index(self.to_disp(range.start)), b.top()),
            point(b.left() + line.x_for_index(self.to_disp(range.end)), b.bottom()),
        ))
    }
    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let local = self.last_bounds?.localize(&p)?;
        let i = self.last_layout.as_ref()?.index_for_x(p.x - local.x)?;
        Some(self.to_utf16(self.from_disp(i)))
    }
}

/// 내용 s 의 바이트 위치 i → 가려 그린 글('•' 반복)의 바이트 위치
fn masked_pos(s: &str, i: usize) -> usize {
    s[..i].chars().count() * MASK.len()
}
/// 가려 그린 글의 바이트 위치 → 내용의 바이트 위치 (넘치면 끝)
fn content_pos(s: &str, i: usize) -> usize {
    s.char_indices().nth(i / MASK.len()).map_or(s.len(), |(b, _)| b)
}

#[test]
fn masked_offsets() {
    let s = "a한b"; // 바이트 0,1,4 / 그린 글 0,3,6
    assert_eq!(masked_pos(s, 4), 6);
    assert_eq!(content_pos(s, 6), 4);
    assert_eq!(content_pos(s, 9), s.len());
    for i in [0, 1, 4, 5] {
        assert_eq!(content_pos(s, masked_pos(s, i)), i);
    }
}

/// 문자열 안 UTF-16 위치 → 바이트 위치 (넘치면 끝)
fn utf16_to_utf8(s: &str, offset: usize) -> usize {
    let mut u16i = 0;
    for (i, ch) in s.char_indices() {
        if u16i >= offset {
            return i;
        }
        u16i += ch.len_utf16();
    }
    s.len()
}

/// i 위치의 단어(글자·숫자 연속) 범위. 공백·기호 위면 그 한 글자.
fn word_at(s: &str, i: usize) -> (usize, usize) {
    let w = |c: char| c.is_alphanumeric() || c == '_';
    let a = s[..i].char_indices().rev().take_while(|&(_, c)| w(c)).last().map_or(i, |(j, _)| j);
    let b = s[i..].char_indices().find(|&(_, c)| !w(c)).map_or(s.len(), |(j, _)| i + j);
    if a == b { (i, s[i..].chars().next().map_or(i, |c| i + c.len_utf8())) } else { (a, b) }
}

#[test]
fn word_bounds() {
    let s = "PyCharm 설정과 라이선스";
    assert_eq!(&s[word_at(s, 2).0..word_at(s, 2).1], "PyCharm");
    assert_eq!(&s[word_at(s, 11).0..word_at(s, 11).1], "설정과");
    assert_eq!(word_at(s, 7), (0, 7)); // 단어 바로 뒤(m 오른쪽 절반 클릭)도 그 단어
    assert_eq!(word_at("a  b", 2), (2, 3)); // 공백 사이면 공백 한 칸
    assert_eq!(&s[word_at(s, s.len()).0..], "라이선스"); // 맨 끝 클릭은 마지막 단어
    assert_eq!(word_at("", 0), (0, 0));
}

#[test]
fn utf16_offsets() {
    assert_eq!(utf16_to_utf8("쿠크", 1), 3);
    assert_eq!(utf16_to_utf8("쿠", 5), 3);
    assert_eq!(utf16_to_utf8("a😀b", 3), 5);
}

struct TextElement(Entity<TextInput>);

struct Prepaint {
    line: Option<ShapedLine>,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
}

impl IntoElement for TextElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, window: &mut Window,
                      cx: &mut App) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, bounds: Bounds<Pixels>,
                _: &mut (), window: &mut Window, cx: &mut App) -> Prepaint {
        let input = self.0.read(cx);
        let style = window.text_style();
        let (text, color) = if input.content.is_empty() {
            (input.placeholder.clone(), theme::muted().into())
        } else if input.masked {
            (MASK.repeat(input.content.chars().count()).into(), style.color)
        } else {
            (input.content.clone(), style.color)
        };
        let run = TextRun { len: text.len(), font: style.font(), color, background_color: None, underline: None, strikethrough: None };
        let marked = input.marked_range.as_ref().map(|m| input.to_disp(m.start)..input.to_disp(m.end));
        let runs = match marked.as_ref() {
            Some(m) => vec![
                TextRun { len: m.start, ..run.clone() },
                TextRun {
                    len: m.end - m.start,
                    underline: Some(UnderlineStyle { color: Some(run.color), thickness: px(1.), wavy: false }),
                    ..run.clone()
                },
                TextRun { len: text.len() - m.end, ..run },
            ]
            .into_iter()
            .filter(|r| r.len > 0)
            .collect(),
            None => vec![run],
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window.text_system().shape_line(text, font_size, &runs, None);
        let sel = input.selected_range.clone();
        let (selection, cursor) = if sel.is_empty() {
            let x = line.x_for_index(input.to_disp(input.cursor()));
            (None, Some(fill(Bounds::new(point(bounds.left() + x, bounds.top()), size(px(2.), bounds.size.height)), gpui::rgb(0x3b82f6))))
        } else {
            let q = Bounds::from_corners(
                point(bounds.left() + line.x_for_index(input.to_disp(sel.start)), bounds.top()),
                point(bounds.left() + line.x_for_index(input.to_disp(sel.end)), bounds.bottom()),
            );
            (Some(fill(q, gpui::rgba(0x3b82f650))), None)
        };
        Prepaint { line: Some(line), cursor, selection }
    }
    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui::InspectorElementId>, bounds: Bounds<Pixels>,
             _: &mut (), p: &mut Prepaint, window: &mut Window, cx: &mut App) {
        let focus = self.0.read(cx).focus_handle.clone();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.0.clone()), cx);
        // 선택 영역·커서는 포커스가 있을 때만 (다른 곳으로 Tab 이동하면 감춘다)
        let focused = focus.is_focused(window);
        if let Some(s) = p.selection.take().filter(|_| focused) {
            window.paint_quad(s)
        }
        let line = p.line.take().unwrap();
        line.paint(bounds.origin, window.line_height(), window, cx).ok();
        if let Some(c) = p.cursor.take().filter(|_| focused) {
            window.paint_quad(c);
        }
        self.0.update(cx, |input, _| {
            input.last_layout = Some(line);
            input.last_bounds = Some(bounds);
        });
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        div()
            .flex()
            .key_context(CTX)
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::enter))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .w_full()
            .overflow_hidden()
            .px_2()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(if focused { gpui::rgb(0x3b82f6) } else { theme::border() })
            .bg(theme::bg())
            .child(TextElement(cx.entity()))
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
