//! Windows 社区前端的进程内会话和离线推理。只使用父进程传入的匿名管道。
//! 许可证：GPL-3.0-or-later
use anyhow::{Result, ensure};
use otoha_rt::{
    composer::{ComposeLruCache, EmptyUserPhrases, run_compose},
    config::RuntimeConfig,
    inference::LoadedPack,
    omp_archive::StagedModelDir,
    pinyin::{PinyinEngine, builtin_double_pinyin_defs},
    protocol::{ComposeRequest, VERSION},
};
use otoha_session::session_fsm::{
    FsmCandidate, FsmConfig, FsmKeyCode as Key, FsmKeyEvent, SessionFsm,
};
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    path::Path,
    time::Instant,
};
use zeroize::{Zeroize, Zeroizing};

#[cfg(windows)]
mod panel;
mod window;

struct Engine {
    pack: LoadedPack,
    pinyin: PinyinEngine,
    cfg: RuntimeConfig,
    windows: window::PredictionWindows,
}

impl Engine {
    fn load(path: &Path) -> Result<Self> {
        let staged = StagedModelDir::open_for_check(path)?;
        let mut pack = LoadedPack::load(staged.path())?;
        let pinyin = PinyinEngine::build(&pack.lexicon, builtin_double_pinyin_defs()[0].clone());
        let mut cfg = RuntimeConfig {
            learning_enabled: false,
            stats_enabled: false,
            auto_app_mode_enabled: false,
            context_disambiguation_enabled: true,
            ..Default::default()
        };
        cfg.sanitize();
        pack.model.apply_runtime_config(&cfg);
        Ok(Self {
            pack,
            pinyin,
            cfg,
            windows: Default::default(),
        })
    }

    fn compose(
        &mut self,
        fsm: &mut SessionFsm,
        cfg: &FsmConfig,
        cycle: bool,
        context: Option<String>,
    ) {
        let (cycle_index, allow_hint) = fsm.prepare_compose_request(cycle, cfg);
        let (cut, prefix) = self.windows.select(fsm, cycle);
        let mut req = ComposeRequest {
            version: VERSION,
            request: 1,
            session: 1,
            raw: fsm.tail()[cut..].into(),
            full_raw: fsm.raw().into(),
            seg_start: fsm.seg_start() + cut,
            confirmed: format!("{}{prefix}", fsm.confirmed()),
            scheme: Some("full_pinyin".into()),
            cycle_index,
            allow_hint,
            client_config_version: 0,
            context_before_cursor: context,
            want_matrix: false,
            pinned_spans: Vec::new(),
            app: None,
            trace_context: None,
        };
        let mut out = run_compose(
            &req,
            &self.cfg,
            // 敏感控件在前端直接放行，普通输入仅在内存中消歧。
            false,
            &mut self.pack.model,
            &self.pack.lexicon,
            &self.pinyin,
            &self.pack.rules,
            &self.pack.policy,
            &EmptyUserPhrases,
            None,
            &mut ComposeLruCache::new(0),
            &mut HashMap::new(),
            Instant::now(),
            &|| false,
        );
        req.context_before_cursor.zeroize();
        // 只拼接候选，不改动状态机中的原始输入和用户确认边界。
        if cut != 0 {
            for cand in &mut out.candidates {
                cand.start = fsm.seg_start();
                cand.text.insert_str(0, prefix);
                if let Some(canonical) = cand.canonical_text.as_mut() {
                    canonical.insert_str(0, prefix);
                }
                if cand.underline_bytes > 0 {
                    cand.underline_bytes += prefix.len();
                }
                cand.preedit.insert_str(0, &fsm.tail()[..cut]);
            }
            if let Some(prev) = out.prev_syllable_cut.as_mut() {
                *prev += cut;
            }
        }
        let display = out.display_preedit.as_deref().unwrap_or("");
        if !cycle
            && !out.is_partial
            && out.sentence_count > 0
            && let Some(top) = out.candidates.first()
            && top.end == fsm.raw().len()
        {
            self.windows.advance(fsm, cut, display, &top.text);
        }
        if cut != 0
            && let Some(shown) = out.display_preedit.as_mut()
        {
            shown.insert_str(0, &fsm.tail()[..cut]);
        }
        let candidates = out
            .candidates
            .into_iter()
            .map(|c| FsmCandidate {
                canonical_text: c.canonical_text.unwrap_or_else(|| c.text.clone()),
                text: c.text,
                preedit: c.preedit,
                comment: c.comment,
                source: c.source,
                start: c.start,
                end: c.end,
                underline_bytes: c.underline_bytes,
                ..Default::default()
            })
            .collect();
        fsm.apply_compose_response(
            out.display_preedit,
            out.prev_syllable_cut,
            candidates,
            out.sentence_count,
            false,
            0,
            cycle,
            cfg,
        );
    }
}

// 可打印键按 ASCII 传输，非打印键占用控制区。零表示只清空会话。
fn key(code: u8) -> Option<FsmKeyEvent> {
    let k = match code {
        1 => Key::Left,
        2 => Key::Right,
        3 => Key::Up,
        4 => Key::Down,
        5 => Key::PageUp,
        6 => Key::PageDown,
        7 => Key::Delete,
        8 => Key::BackSpace,
        9 => Key::Tab,
        10 => Key::Home,
        11 => Key::End,
        13 => Key::Return,
        27 => Key::Escape,
        32 => Key::Space,
        33..=126 => Key::Ascii,
        _ => return None,
    };
    Some(FsmKeyEvent::new(
        k,
        if k == Key::Ascii { code } else { 0 },
        0,
        0,
    ))
}

// 一个回复只有一个写入者。长度按字节计，文本为三个带长度的 UTF-16LE 字段。
fn frame(s: &SessionFsm, consumed: bool, external: bool) -> Result<Zeroizing<Vec<u8>>> {
    let mut panel = Zeroizing::new(String::new());
    let mut preedit = Zeroizing::new(String::new());
    if !external && s.is_composing() {
        preedit.push_str(s.confirmed());
        let cursor = s.cursor().saturating_sub(s.seg_start()).min(s.tail().len());
        let (left, right) = s.tail().split_at(cursor);
        preedit.push_str(left);
        preedit.push('│');
        preedit.push_str(right);
        for (i, c) in s
            .candidates()
            .iter()
            .skip(s.current_page() * s.page_size())
            .take(s.page_size())
            .enumerate()
        {
            if i != 0 {
                panel.push('\n');
            }
            panel.push(if i == s.page_offset() { '▶' } else { '　' });
            panel.push(char::from(b'1' + i as u8));
            panel.push(' ');
            panel.push_str(&c.text);
        }
    }
    let flags = u8::from(consumed) | (u8::from(external && s.is_composing()) << 1);
    let mut buf = Zeroizing::new(vec![0, 0, flags]);
    for text in [&s.last_commit().commit_text, &*preedit, &*panel] {
        let len = u16::try_from(text.encode_utf16().count())?;
        buf.extend(len.to_le_bytes());
        buf.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    }
    ensure!(buf.len() <= 32768, "输出超长");
    let n = (buf.len() - 2) as u16;
    buf[..2].copy_from_slice(&n.to_le_bytes());
    Ok(buf)
}

// 兼容旧前端的单字节按键。扩展帧只带当前请求的上文，按 UTF-16 代码单元限长。
fn read_context(input: &mut impl Read, code: &mut u8) -> Result<Option<String>> {
    if *code != 0xfe {
        return Ok(None);
    }
    let mut header = [0; 2];
    input.read_exact(&mut header)?;
    *code = header[0];
    let len = header[1] as usize;
    ensure!(len <= 64 && key(*code).is_some(), "输入帧无效");
    let mut bytes = Zeroizing::new([0u8; 128]);
    input.read_exact(&mut bytes[..2 * len])?;
    let mut units = bytes[..2 * len]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes(*b))
        .peekable();
    if units.peek().is_some_and(|c| (0xdc00..=0xdfff).contains(c)) {
        units.next();
    }
    let text: String = char::decode_utf16(units).map_while(Result::ok).collect();
    Ok((!text.is_empty()).then_some(text))
}

fn serve(
    mut engine: Engine,
    mut input: impl Read,
    mut output: impl Write,
    mut publish: Option<impl FnMut(&SessionFsm, [i32; 4])>,
) -> Result<()> {
    let mut session = SessionFsm::new();
    let cfg = FsmConfig {
        tools_calculator: false,
        tools_unicode: false,
        ..Default::default()
    };
    let external = publish.is_some();
    let use_context = external
        || std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--context"));
    output.write_all(if external {
        b"OTS3"
    } else if use_context {
        b"OTS2"
    } else {
        b"OTS1"
    })?;
    output.flush()?;
    let mut code = [0];
    loop {
        let mut caret = [0; 4];
        if external {
            let mut bytes = [0; 16];
            if input.read(&mut bytes[..1])? == 0 {
                break;
            }
            input.read_exact(&mut bytes[1..])?;
            for (v, b) in caret.iter_mut().zip(bytes.as_chunks::<4>().0) {
                *v = i32::from_le_bytes(*b);
            }
            input.read_exact(&mut code)?;
        } else if input.read(&mut code)? == 0 {
            break;
        }
        let mut context = Zeroizing::new(if use_context {
            read_context(&mut input, &mut code[0])?
        } else {
            None
        });
        let consumed = if let Some(ev) = key(code[0]) {
            if session.raw().len() >= 256 && (code[0].is_ascii_lowercase() || code[0] == b'\'') {
                // 编码已满时保留待选内容，仍允许退格、撤销与选词。
                true
            } else {
                let action = session.on_key(ev, &cfg);
                if action.need_compose {
                    engine.compose(&mut session, &cfg, action.is_cycle_or_hint, context.take());
                }
                action.consumed
            }
        } else {
            session.clear_privacy_and_quotes();
            false
        };
        if !session.is_composing() {
            engine.windows.clear();
            engine.pack.model.clear_all_context_caches();
        }
        if let Some(draw) = publish.as_mut() {
            draw(&session, caret);
        }
        output.write_all(&frame(&session, consumed, external)?)?;
        output.flush()?;
    }
    Ok(())
}

fn main() -> Result<()> {
    #[cfg(windows)]
    let popup = if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--panel")) {
        Some(panel::start()?)
    } else {
        None
    };
    #[cfg(not(windows))]
    let popup: Option<fn(&SessionFsm, [i32; 4])> = None;
    let path = std::env::current_exe()?.with_file_name("model.omp");
    let engine = Engine::load(&path)?;
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--check")) {
        return Ok(());
    }
    serve(engine, io::stdin().lock(), io::stdout().lock(), popup)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_context_frame() {
        let mut code = 0xfe;
        let mut frame = &[b'n', 2, 0, 0xdc, 0x60, 0x4f][..];
        assert_eq!(
            read_context(&mut frame, &mut code).unwrap().as_deref(),
            Some("你")
        );
        assert_eq!(code, b'n');
        assert!(read_context(&mut frame, &mut code).unwrap().is_none());
        assert!(read_context(&mut &[b'n', 65][..], &mut 0xfe).is_err());
        assert!(read_context(&mut &[b'n', 1][..], &mut 0xfe).is_err());
    }

    #[test]
    fn codes_and_empty_frame() {
        assert!(key(0).is_none() && key(255).is_none());
        assert_eq!(key(8).unwrap().key, Key::BackSpace);
        assert_eq!(key(b'n').unwrap().ascii_ch, b'n');
        assert_eq!(key(32).unwrap().key, Key::Space);
        assert_eq!(
            &**frame(&SessionFsm::new(), false, false).unwrap(),
            &[7, 0, 0, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn privacy_reset_clears_preedit_and_commit() {
        let mut fsm = SessionFsm::new();
        for k in [b'n', b'i', 13, b'h'] {
            fsm.on_key(key(k).unwrap(), &FsmConfig::default());
        }
        assert!(fsm.is_composing());
        fsm.clear_privacy_and_quotes();
        assert_eq!(frame(&fsm, false, false).unwrap().len(), 9);
    }
}
