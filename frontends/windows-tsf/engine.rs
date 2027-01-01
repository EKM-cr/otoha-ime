//! Windows 社区前端的进程内会话和离线推理。只使用父进程传入的匿名管道。
//! 许可证：GPL-3.0-or-later
use anyhow::{Result, ensure};
use otoha_rt::{
    composer::{ComposeLruCache, run_compose},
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

mod matrix;
mod memory;
#[cfg(windows)]
mod panel;
mod preferences;
mod window;
use preferences::Preferences;

struct Engine {
    memory: memory::Memory,
    prefs: Preferences,
    pack: LoadedPack,
    pinyin: PinyinEngine,
    cfg: RuntimeConfig,
    windows: window::PredictionWindows,
}

impl Engine {
    fn load(path: &Path) -> Result<Self> {
        let staged = StagedModelDir::open_for_check(path)?;
        let mut pack = LoadedPack::load(staged.path())?;
        let prefs = Preferences::read();
        let custom = preferences::home()
            .map(|dir| dir.join("custom_double_pinyin.json"))
            .filter(|file| {
                prefs.scheme == "custom"
                    && file
                        .metadata()
                        .is_ok_and(|m| m.is_file() && m.len() < 65536)
            })
            .map(|file| otoha_rt::pinyin::load_custom_double_pinyin(&file))
            .unwrap_or_else(|| builtin_double_pinyin_defs().remove(0));
        let pinyin = PinyinEngine::build(&pack.lexicon, custom);
        let mut cfg = RuntimeConfig {
            learning_enabled: false,
            stats_enabled: false,
            auto_app_mode_enabled: false,
            context_disambiguation_enabled: !prefs.no_context,
            input_scheme: if prefs.scheme.is_empty() {
                "full_pinyin".into()
            } else {
                prefs.scheme.clone()
            },
            traditional_chinese: prefs.traditional,
            candidate_page_size: prefs.size() as usize,
            typo_1edit_enabled: prefs.typo,
            fuzzy_pinyin_mask: prefs.fuzzy & 2047,
            candidate_underline: !prefs.no_underline,
            double_pinyin_preedit_mode: if prefs.compact {
                "compact".into()
            } else {
                "expanded".into()
            },
            ..Default::default()
        };
        cfg.sanitize();
        pack.model.apply_runtime_config(&cfg);
        Ok(Self {
            memory: Default::default(),
            prefs,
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
        // 明确的等号入口不与普通拼音抢首选，也能直接输入日期等关键词。
        if cfg.tools_calculator
            && fsm.seg_start() == 0
            && let Some(name) = fsm.raw().strip_prefix('=')
            && matches!(
                name,
                "date" | "time" | "datetime" | "timestamp" | "utc" | "lunar" | "uuid" | "hex"
            )
        {
            let items = otoha_rt::tools::evaluate_tools(name, &self.cfg.tools_enabled)
                .into_iter()
                .map(|v| FsmCandidate {
                    canonical_text: v.text.clone(),
                    text: v.text,
                    preedit: fsm.raw().into(),
                    comment: v.comment,
                    source: "otoha_tool".into(),
                    end: fsm.raw().len(),
                    ..Default::default()
                })
                .collect();
            fsm.apply_compose_response(None, None, items, 0, false, 0, false, cfg);
            return;
        }
        let full = self.prefs.no_windows
            || self.cfg.input_scheme != "full_pinyin"
            || fsm.is_matrix_active()
            || !fsm.pinned_spans().is_empty();
        let (cut, prefix) = self.windows.select(fsm, cycle || full);
        let mut req = ComposeRequest {
            version: VERSION,
            request: 1,
            session: 1,
            raw: fsm.tail()[cut..].into(),
            full_raw: fsm.raw().into(),
            seg_start: fsm.seg_start() + cut,
            confirmed: format!("{}{prefix}", fsm.confirmed()),
            scheme: Some(self.cfg.input_scheme.clone()),
            cycle_index,
            allow_hint,
            client_config_version: 0,
            context_before_cursor: context,
            want_matrix: fsm.want_matrix(),
            pinned_spans: fsm.pinned_spans().iter().map(matrix::pin).collect(),
            app: None,
            trace_context: None,
        };
        let has_context = req
            .context_before_cursor
            .as_ref()
            .is_some_and(|s| !s.trim().is_empty());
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
            &self.prefs,
            self.cfg.learning_enabled.then_some(&self.memory.index),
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
        if !full
            && !cycle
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
        let mut candidates: Vec<_> = out
            .candidates
            .into_iter()
            .map(|c| FsmCandidate {
                canonical_text: c.canonical_text.unwrap_or_else(|| c.text.clone()),
                text: c.text,
                preedit: c.preedit,
                comment: c.comment,
                source: c.source,
                learned_pinyin_key: c.learned_pinyin_key.unwrap_or_default(),
                learned_word: c.learned_word.unwrap_or_default(),
                start: c.start,
                end: c.end,
                underline_bytes: if self.prefs.no_underline {
                    0
                } else {
                    c.underline_bytes
                },
                ..Default::default()
            })
            .collect();
        self.memory.rank(
            &mut candidates,
            fsm.raw().len(),
            !cycle && !fsm.is_matrix_active() && cut == 0 && fsm.pinned_spans().is_empty(),
            has_context,
        );
        fsm.apply_compose_response(
            out.display_preedit,
            out.prev_syllable_cut,
            candidates,
            out.sentence_count,
            out.hint_eligible,
            out.hint_delay_ms as i32,
            cycle,
            cfg,
        );
        if req.want_matrix {
            if let Some(m) = out.matrix.filter(|m| !m.char_columns.is_empty()) {
                fsm.apply_matrix_payload(matrix::payload(m));
            } else {
                fsm.matrix_collapse();
            }
        }
    }
}

// 可打印键按 ASCII 传输，非打印键占用控制区。零表示只清空会话。
fn key(code: u8) -> Option<FsmKeyEvent> {
    use otoha_session::session_fsm::{FSM_MOD_CTRL, FSM_MOD_SHIFT};
    if code == 0xac {
        return Some(FsmKeyEvent::new(Key::BackSpace, 0, FSM_MOD_SHIFT, 0));
    }
    if (0xa0..=0xa8).contains(&code) {
        let k = [
            Key::Left,
            Key::Right,
            Key::BackSpace,
            Key::Delete,
            Key::Home,
            Key::End,
            Key::Down,
            Key::Up,
            Key::Ascii,
        ][(code - 0xa0) as usize];
        return Some(FsmKeyEvent::new(
            k,
            if code == 0xa8 { b'.' } else { 0 },
            FSM_MOD_CTRL,
            0,
        ));
    }
    if code == 0xa9 || code == 0xaa {
        return Some(FsmKeyEvent::new(
            if code == 0xa9 { Key::Tab } else { Key::Return },
            0,
            FSM_MOD_SHIFT,
            0,
        ));
    }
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

fn preedit(s: &SessionFsm) -> (String, usize) {
    let (tail, pos, _) = otoha_session::text::compute_preedit_display_and_cursor(
        s.tail().as_bytes(),
        s.display_preedit().as_bytes(),
        s.cursor().saturating_sub(s.seg_start()),
    );
    (
        format!("{}{}", s.confirmed(), String::from_utf8_lossy(tail)),
        s.confirmed().len() + pos,
    )
}
// 一个回复只有一个写入者。长度按字节计，文本为三个带长度的 UTF-16LE 字段。
fn frame(s: &SessionFsm, consumed: bool, external: bool) -> Result<Zeroizing<Vec<u8>>> {
    let mut panel = Zeroizing::new(String::new());
    let mut preedit = Zeroizing::new(String::new());
    if !external && s.is_composing() {
        let (formatted, cursor) = self::preedit(s);
        let (left, right) = formatted.split_at(cursor);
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
    let flags = u8::from(consumed)
        | (u8::from(external && s.is_composing()) << 1)
        | (u8::from(s.is_matrix_active()) << 2);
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
    ensure!(
        len <= 64 && (key(*code).is_some() || *code == 0x90),
        "输入帧无效"
    );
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
    session.ascii_punct = engine.prefs.ascii_punct;
    let external = publish.is_some();
    // 只向支持成功上屏回执的新版系统前端开放学习。离线试打与旧进程不写入。
    let personal = external && std::env::args_os().any(|a| a == "--personal");
    if personal {
        let mut n = [0];
        input.read_exact(&mut n)?;
        let mut app = vec![0; n[0] as usize];
        input.read_exact(&mut app)?;
        let app = if engine.prefs.remember_apps {
            std::str::from_utf8(&app).unwrap_or_default()
        } else {
            ""
        };
        engine.cfg.learning_enabled = engine.prefs.learn_words;
        engine.memory = memory::Memory::open(preferences::home(), engine.prefs.learn_words, app);
    }
    session.set_matrix_config(otoha_session::matrix_state::MatrixConfig {
        chunk_grid_enabled: external,
        ..Default::default()
    });
    let cfg = FsmConfig {
        tools_calculator: !engine.prefs.no_tools,
        tools_unicode: !engine.prefs.no_tools,
        comma_period_paging: engine.prefs.comma_paging,
        brace_punct_mode: engine.prefs.brace.min(2),
        page_size: if external { engine.prefs.size() } else { 5 },
        scheme_uses_semicolon: engine
            .pinyin
            .scheme_uses_semicolon(&engine.cfg.input_scheme),
        ..Default::default()
    };
    let use_context = external
        || std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--context"));
    output.write_all(if external {
        b"OTS3"
    } else if use_context {
        b"OTS2"
    } else {
        b"OTS1"
    })?;
    // 仅新客户端请求此字节，旧进程仍可用原有握手。关闭消歧时宿主跳过读取。
    if std::env::args_os().any(|a| a == "--preferences") {
        let mut flags = u8::from(!engine.prefs.no_context);
        if personal {
            flags |= u8::from(engine.prefs.learn_words) << 1;
            flags |= u8::from(engine.prefs.remember_apps) << 2;
            flags |= u8::from(engine.memory.initial == Some(true)) << 3;
        }
        output.write_all(&[flags])?;
    }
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
        if engine.prefs.no_context {
            context.zeroize();
        }
        let k = code[0];
        // 单向回执和模式通知不产生候选帧，不能推进鼠标帧号。
        if personal && (0xb0..=0xb2).contains(&k) {
            if k == 0xb0 {
                engine.memory.accept();
            } else {
                engine.memory.set_mode(k == 0xb2);
            }
            continue;
        }
        if engine.cfg.learning_enabled && !session.is_composing() && k.is_ascii_lowercase() {
            engine.memory.refresh();
        }
        if !session.is_composing() && matches!(k, b'.' | b':') {
            session.last_key_was_digit = context
                .as_deref()
                .is_some_and(|s| s.ends_with(|c: char| c.is_ascii_digit()));
        }
        let action = match k {
            // 工具模式的数字键用于输入数值，点击必须直接选中对应候选。
            0x81..=0x89 if session.is_composing() && !session.is_matrix_active() => session
                .select_candidate(
                    session.current_page() * session.page_size() + (k - 0x81) as usize,
                    "",
                    false,
                ),
            #[cfg(windows)]
            0x90 if session.is_matrix_active() => panel::apply_click(&mut session, &cfg),
            0xab if session.is_composing() => {
                session.matrix_collapse();
                session.on_key(key(13).unwrap(), &cfg)
            }
            // 编码达到上限仍允许翻页、退格与提交。
            33..=126
                if session.raw().len() >= 256
                    && (k.is_ascii_lowercase()
                        || matches!(k, b'\'' | b';')
                        || session.raw().starts_with('=')
                        || session.raw().starts_with("u+")) =>
            {
                session.on_key(FsmKeyEvent::new(Key::Other, 0, 0, 0), &cfg)
            }
            _ => {
                if let Some(ev) = key(k) {
                    session.on_key(ev, &cfg)
                } else {
                    session.clear_privacy_and_quotes();
                    Default::default()
                }
            }
        };
        if action.has_forget
            && let Some(c) = session.candidates().get(action.forget_candidate_idx)
            && engine.memory.forget(c)
        {
            session.on_forget_succeeded();
            engine.compose(&mut session, &cfg, false, context.take());
        } else if action.need_compose {
            engine.compose(&mut session, &cfg, action.is_cycle_or_hint, context.take());
        }
        engine
            .memory
            .stage(session.last_commit(), k, &engine.pack.lexicon);
        let consumed = action.consumed;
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
