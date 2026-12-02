use super::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{GetKeyboardLayout, ToUnicodeEx, VK_CAPITAL, VK_SHIFT},
    TextServices::{
        CLSID_TF_InputProcessorProfiles, ITfInputProcessorProfileMgr, GUID_TFCAT_TIP_KEYBOARD,
        TF_INPUTPROCESSORPROFILE,
    },
};

#[path = "../../shared/russian_mirror.rs"]
pub(crate) mod data;

pub const LANG: u16 = 0x0419;
pub const PROFILE: GUID = GUID::from_u128(0x99a66820_323d_4df8_b5e9_b58ddf5847d1);

pub fn manager() -> Result<ITfInputProcessorProfileMgr> {
    unsafe { CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER) }
}

fn profile(manager: Option<&ITfInputProcessorProfileMgr>) -> Option<TF_INPUTPROCESSORPROFILE> {
    let mut profile = TF_INPUTPROCESSORPROFILE::default();
    unsafe { manager?.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut profile) }.ok()?;
    (profile.clsid == CLSID_PANGYI && profile.guidProfile == PROFILE && profile.langid == LANG)
        .then_some(profile)
}

fn standard_letter(scan: u32, upper: bool) -> Option<char> {
    let (keys, offset) = match scan {
        0x29 => ("ё", 0),
        0x10..=0x1b => ("йцукенгшщзхъ", scan - 0x10),
        0x1e..=0x28 => ("фывапролджэ", scan - 0x1e),
        0x2c..=0x34 => ("ячсмитьбю", scan - 0x2c),
        _ => return None,
    };
    let letter = keys.chars().nth(offset as usize)?;
    if upper {
        letter.to_uppercase().next()
    } else {
        Some(letter)
    }
}

fn character(active: &TF_INPUTPROCESSORPROFILE, vk: WPARAM, lp: LPARAM) -> Option<char> {
    let mut state = [0u8; 256];
    state[VK_SHIFT.0 as usize] = if shift_down() { 0x80 } else { 0 };
    state[VK_CAPITAL.0 as usize] = u8::from(caps_on());
    let current = unsafe { GetKeyboardLayout(0) };
    let layout = if current.0 as u16 == LANG {
        current
    } else {
        active.hklSubstitute
    };
    let scan = ((lp.0 as u32) >> 16) & 0x1ff;
    let layout = if layout.0 as u16 != LANG {
        if let Some(letter) = standard_letter(scan, shift_down() ^ caps_on()) {
            return Some(letter);
        }
        current
    } else {
        layout
    };
    let mut out = [0u16; 4];
    // Flag 4 keeps the layout's dead-key state unchanged while testing a key.
    let count = unsafe { ToUnicodeEx(vk.0 as u32, scan, &state, &mut out, 4, layout) };
    if count == 1 {
        char::from_u32(out[0].into()).filter(|c| !c.is_control())
    } else {
        None
    }
}

fn lookup(prefix: &str) -> Vec<(String, String)> {
    let root = std::path::PathBuf::from(settings::cfg_file());
    let user = root
        .parent()
        .map(|dir| data::directory(dir).join("user-dict.tsv"))
        .and_then(|path| {
            use std::io::Read;
            let file = std::fs::File::open(path).ok()?;
            let mut text = String::new();
            file.take(262145).read_to_string(&mut text).ok()?;
            (text.len() <= 262144).then_some(text)
        })
        .unwrap_or_default();
    data::builtin().lookup(&data::Index::from_tsv(&user, true), prefix)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Insert(char),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Cancel,
    Move(isize),
    Page(isize),
    Commit,
    Pick(usize),
    Append(char),
}

fn action(vk: usize, c: Option<char>, composing: bool, rows: usize) -> Option<Action> {
    if let Some(c) = c.filter(|c| data::is_letter(*c)) {
        return Some(Action::Insert(c));
    }
    if !composing {
        return None;
    }
    Some(match vk {
        0x08 => Action::Backspace,
        0x2e => Action::Delete,
        0x25 => Action::Left,
        0x27 => Action::Right,
        0x24 => Action::Home,
        0x23 => Action::End,
        0x1b => Action::Cancel,
        0x26 if rows > 0 => Action::Move(-1),
        0x28 | 0x09 if rows > 0 => Action::Move(1),
        0x21 if rows > 0 => Action::Page(-1),
        0x22 if rows > 0 => Action::Page(1),
        0x20 | 0x0d => Action::Commit,
        0x31..=0x39 if c == char::from_u32(vk as u32) && vk - 0x31 < rows => {
            Action::Pick(vk - 0x31)
        }
        _ => Action::Append(c?),
    })
}

fn edit(text: &mut String, cursor: usize, action: Action) -> usize {
    let previous = text[..cursor]
        .char_indices()
        .next_back()
        .map_or(cursor, |(i, _)| i);
    let next = cursor + text[cursor..].chars().next().map_or(0, char::len_utf8);
    match action {
        Action::Insert(c) if text.chars().count() < 80 => {
            text.insert(cursor, c);
            cursor + c.len_utf8()
        }
        Action::Backspace => {
            text.replace_range(previous..cursor, "");
            previous
        }
        Action::Delete => {
            text.replace_range(cursor..next, "");
            cursor
        }
        Action::Left => previous,
        Action::Right => next,
        Action::Home => 0,
        Action::End => text.len(),
        _ => cursor,
    }
}

impl TextService {
    pub(super) fn mirror_profile(&self) -> Option<TF_INPUTPROCESSORPROFILE> {
        profile(self.profile_manager.borrow().as_ref())
    }

    pub(super) fn mirror_claim(
        &self,
        active: &TF_INPUTPROCESSORPROFILE,
        vk: WPARAM,
        lp: LPARAM,
    ) -> bool {
        if self.mirror_buffer.get() && self.mirror_quick_add(vk, lp).is_some() {
            return true;
        }
        if command_modifier_down() {
            return false;
        }
        let composing = self.mirror_buffer.get() && !self.buf.borrow().is_empty();
        let rows = if composing {
            UI_CANDS.lock().unwrap().len()
        } else {
            0
        };
        action(vk.0, character(active, vk, lp), composing, rows).is_some()
    }

    pub(super) fn sync_direction(&self, mirror: bool, context: Option<&ITfContext>) {
        if self.mirror_buffer.replace(mirror) == mirror {
            return;
        }
        status::set_active(self.active.get() && !mirror);
        if !self.buf.borrow().is_empty() {
            self.mirror_finish(context, None);
        }
    }

    fn mirror_quick_add(&self, vk: WPARAM, lp: LPARAM) -> Option<quick_add::Candidate> {
        let key = settings::quick_add_key();
        if key == 0
            || vk.0 != 0x6f + usize::from(key)
            || !self.active.get()
            || !quick_add::matches_chord(
                key,
                vk.0,
                ctrl_only(),
                shift_down(),
                key_down(0xa5),
                lp.0 & (1 << 30) != 0,
            )
            || self.buf.borrow().is_empty()
            || !unsafe { cand::visible() }
        {
            return None;
        }
        let (head, chinese) = row_at(unsafe { cand::current_index() })?;
        Some(quick_add::Candidate {
            reading: head.clone(),
            head,
            russian: chinese,
        })
    }

    pub(super) fn mirror_key(
        &self,
        active: &TF_INPUTPROCESSORPROFILE,
        context: Option<&ITfContext>,
        vk: WPARAM,
        lp: LPARAM,
    ) -> Result<BOOL> {
        self.sync_direction(true, context);
        if let Some(candidate) = self.mirror_quick_add(vk, lp) {
            unsafe {
                cand::quick_add_for(candidate, true);
            }
            return Ok(BOOL(1));
        }
        if command_modifier_down() {
            return Ok(BOOL(0));
        }
        let composing = !self.buf.borrow().is_empty();
        let rows = UI_CANDS.lock().unwrap().len();
        let Some(action) = action(vk.0, character(active, vk, lp), composing, rows) else {
            return Ok(BOOL(0));
        };
        match action {
            Action::Move(delta) => move_sel(delta),
            Action::Page(delta) => {
                flip_page(delta);
            }
            Action::Cancel => self.mirror_finish(context, None),
            Action::Commit | Action::Pick(_) | Action::Append(_) => {
                let row = if let Action::Pick(index) = action {
                    row_at(index)
                } else {
                    selected_row()
                };
                if let Some((head, _)) = &row {
                    if let Some(root) = std::path::Path::new(&settings::cfg_file()).parent() {
                        let _ = data::note_choice(&data::directory(root), head);
                    }
                }
                let mut text = row.map_or_else(|| self.buf.borrow().clone(), |(head, _)| head);
                if let Action::Append(c) = action {
                    text.push(c);
                }
                self.mirror_finish(context, Some(&text));
            }
            _ => {
                let mut buffer = self.buf.borrow_mut();
                let cursor = edit(&mut buffer, self.cursor.get(), action);
                self.cursor.set(cursor);
                let utf16_cursor = buffer[..cursor].encode_utf16().count();
                let key = buffer.clone();
                drop(buffer);
                if key.is_empty() {
                    self.mirror_finish(context, None);
                } else if matches!(
                    action,
                    Action::Left | Action::Right | Action::Home | Action::End
                ) {
                    if let Some(ctx) = context {
                        let session: ITfEditSession = CaretSession {
                            ctx: ctx.clone(),
                            sel: utf16_cursor,
                        }
                        .into();
                        let _ = unsafe {
                            ctx.RequestEditSession(
                                self.client_id.get(),
                                &session,
                                TF_CONTEXT_EDIT_CONTEXT_FLAGS(TF_ES_SYNC.0 | TF_ES_READWRITE.0),
                            )
                        };
                    }
                } else {
                    unsafe {
                        cand::set_preedit(&key);
                        cand::set_sentence(None);
                    }
                    cand::set_mirror(true);
                    *ALL_CANDS.lock().unwrap() = lookup(&key);
                    PAGE.store(0, Ordering::Relaxed);
                    refresh_page();
                    if let Some(ctx) = context {
                        let sink: ITfCompositionSink = unsafe { self.cast()? };
                        let session: ITfEditSession = CompSession {
                            ctx: ctx.clone(),
                            text: key.encode_utf16().collect(),
                            sink,
                            sel: utf16_cursor,
                        }
                        .into();
                        let _ = unsafe {
                            ctx.RequestEditSession(
                                self.client_id.get(),
                                &session,
                                TF_CONTEXT_EDIT_CONTEXT_FLAGS(TF_ES_SYNC.0 | TF_ES_READWRITE.0),
                            )
                        };
                    }
                    if let Some((x, y)) = *PENDING_CAND.lock().unwrap() {
                        unsafe {
                            cand_update(x, y);
                        }
                    } else if UI_CANDS.lock().unwrap().is_empty() {
                        unsafe {
                            cand_hide();
                        }
                    }
                }
            }
        }
        Ok(BOOL(1))
    }

    fn mirror_finish(&self, context: Option<&ITfContext>, commit: Option<&str>) {
        self.buf.borrow_mut().clear();
        self.cursor.set(0);
        UI_CANDS.lock().unwrap().clear();
        ALL_CANDS.lock().unwrap().clear();
        PAGE.store(0, Ordering::Relaxed);
        unsafe {
            cand::set_preedit("");
            cand::set_sentence(None);
            cand_hide();
        }
        if let Some(text) = commit {
            self.commit_text(context, text);
        } else if let Some(ctx) = context {
            let session: ITfEditSession = EndSession.into();
            let _ = unsafe {
                ctx.RequestEditSession(
                    self.client_id.get(),
                    &session,
                    TF_CONTEXT_EDIT_CONTEXT_FLAGS(TF_ES_SYNC.0 | TF_ES_READWRITE.0),
                )
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editing_preserves_utf8_boundaries() {
        let mut text = "при".to_owned();
        let cursor = edit(&mut text, 6, Action::Left);
        let cursor = edit(&mut text, cursor, Action::Insert('Ё'));
        let cursor = edit(&mut text, cursor, Action::Delete);
        assert_eq!((text.as_str(), cursor), ("прЁ", 6));
        assert_eq!(edit(&mut text, cursor, Action::Backspace), 4);
        assert_eq!(text, "пр");
    }

    #[test]
    fn russian_oem_letters_and_candidate_selection() {
        assert_eq!(standard_letter(0x29, true), Some('Ё'));
        assert_eq!(standard_letter(0x19, false), Some('з'));
        assert_eq!(standard_letter(0x12c, false), None);
        assert!(action(0xc0, Some('ё'), false, 0) == Some(Action::Insert('ё')));
        assert!(action(0x31, Some('1'), true, 2) == Some(Action::Pick(0)));
        assert!(action(0x31, Some('!'), true, 2) == Some(Action::Append('!')));
        assert!(action(0x0d, None, true, 0) == Some(Action::Commit));
        assert!(action(0x0d, None, false, 0).is_none());
    }
}
