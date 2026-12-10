use crate::{
    App,
    model::{Catalog, Plan},
    path,
};
use std::{ffi::OsString, fs, io, os::windows::ffi::OsStringExt, path::PathBuf};
use windows_sys::Win32::UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::GetActiveWindow};

fn choose(save: Option<&str>) -> Result<Option<PathBuf>, String> {
    use std::os::windows::ffi::OsStrExt;
    let dir = path().parent().unwrap().to_path_buf();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let initial: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut buf = vec![0u16; 32768];
    if let Some(name) = save {
        let safe: String = name
            .chars()
            .filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c))
            .take(100)
            .collect();
        for (dst, c) in buf.iter_mut().zip(format!("{safe}.md").encode_utf16()) {
            *dst = c
        }
    }
    let filter: Vec<_> = "Markdown (*.md)\0*.md\0\0".encode_utf16().collect();
    unsafe {
        let mut d: OPENFILENAMEW = std::mem::zeroed();
        d.lStructSize = std::mem::size_of_val(&d) as u32;
        d.hwndOwner = GetActiveWindow();
        d.lpstrFilter = filter.as_ptr();
        d.lpstrInitialDir = initial.as_ptr();
        d.lpstrDefExt = windows_sys::w!("md");
        d.lpstrFile = buf.as_mut_ptr();
        d.nMaxFile = buf.len() as u32;
        d.Flags = OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if save.is_some() {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            };
        let ok = if save.is_some() {
            GetSaveFileNameW(&mut d)
        } else {
            GetOpenFileNameW(&mut d)
        };
        if ok == 0 {
            let err = CommDlgExtendedError();
            return if err == 0 {
                Ok(None)
            } else {
                Err(format!("Ошибка выбора файла {err}"))
            };
        }
    }
    Ok(Some(
        OsString::from_wide(&buf[..buf.iter().position(|&x| x == 0).unwrap()]).into(),
    ))
}
pub fn markdown(p: &Plan) -> String {
    format!(
        "# {}\n\n```json\n{}\n```\n",
        p.name,
        serde_json::to_string_pretty(p).unwrap()
    )
}
fn parse(text: &str, db: &Catalog) -> Result<Plan, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.lines();
    let mut heading = None;
    loop {
        let line = lines.next().ok_or("Нет блока JSON с пресетом")?.trim();
        if line
            .strip_prefix("```")
            .is_some_and(|lang| lang.trim().eq_ignore_ascii_case("json"))
        {
            break;
        }
        if heading.is_none() {
            heading = line.strip_prefix("# ").map(str::trim);
        }
    }
    let mut json = String::new();
    loop {
        let line = lines.next().ok_or("Незакрытый блок JSON")?;
        if line.trim() == "```" {
            break;
        }
        json.push_str(line);
        json.push('\n');
    }
    let mut p: Plan = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    // Older exports may have a generic document title.
    if p.name.trim().is_empty() {
        p.name = heading.unwrap_or_default().into();
    }
    let b = db.get(&p.base).ok_or("Неизвестный тип предмета")?;
    if p.exact.as_ref().is_some_and(|name| !b.names.contains(name)) {
        return Err("Неизвестная точная база".into());
    }
    if p.open_slots.iter().flatten().flatten().any(|&v| v > 1) {
        return Err("У Magic свободно 0 или 1 место каждой стороны".into());
    }
    if p.filters.iter().any(|(k, &t)| {
        !b.mods
            .get(k)
            .is_some_and(|m| t > 0 && t <= m.tiers.len() && p.allows_mod(m))
    }) || !(1..=2).contains(&p.size[0])
        || !(1..=4).contains(&p.size[1])
    {
        return Err("Проверьте размер и тиры пресета".into());
    }
    let exists = |id: usize| id < 9 || p.extra.contains_key(&id);
    if p.extra
        .iter()
        .any(|(&id, a)| !(9..=u32::MAX as usize).contains(&id) || !matches!(a.kind, 1 | 3..=9))
        || p.areas
            .keys()
            .chain(p.excluded.keys())
            .chain(p.labels.keys())
            .any(|&id| !exists(id))
        || p.unchecked_outputs
            .iter()
            .any(|&id| !exists(id) || p.kind(id) != 7)
    {
        return Err("Повреждены ссылки на карточки".into());
    }
    for g in std::iter::once(&p.grid).chain(p.areas.values()) {
        if !(1..=24).contains(&g.columns)
            || !(1..=24).contains(&g.rows)
            || g.bounds.is_some_and(|[(x, y), (r, b)]| {
                let w = i64::from(r) - i64::from(x);
                let h = i64::from(b) - i64::from(y);
                // Grid::center multiplies the span by (2 * index + 1) in i32.
                let invalid = |span: i64, cells: usize| {
                    let n = cells as i64;
                    span < n || span * (2 * n - 1) > i64::from(i32::MAX)
                };
                invalid(w, g.columns) || invalid(h, g.rows)
            })
        {
            return Err("Повреждены размеры сетки".into());
        }
    }
    if p.excluded.iter().any(|(&id, cells)| {
        let g = p.area(id);
        cells.iter().any(|&n| n >= g.rows * g.columns)
    }) {
        return Err("Номер клетки вне сетки".into());
    }
    p.migrate_currency();
    let mut seen = std::collections::BTreeSet::new();
    for (&tab, c) in &p.currency_tabs {
        if tab < 9
            || p.kind(tab) != 1
            || c.items
                .iter()
                .any(|&id| id < 9 || !matches!(p.kind(id), 3 | 4 | 8 | 9) || !seen.insert(id))
        {
            return Err("Повреждена разметка валюты".into());
        }
    }
    if p.extra.iter().any(|(id, a)| match a.kind {
        1 => !p.currency_tabs.contains_key(id),
        3 | 4 | 8 | 9 => !seen.contains(id),
        _ => false,
    }) {
        return Err("Карточка валюты без вкладки".into());
    }
    Ok(p)
}
fn replace_file(file: &std::path::Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let mut tmp = file.as_os_str().to_owned();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let mut out = fs::File::create_new(&tmp)?;
    let result = out.write_all(bytes).and_then(|_| out.sync_all());
    drop(out);
    let result = result.and_then(|_| fs::rename(&tmp, file));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn save_config(file: &std::path::Path, bytes: Vec<u8>, saved: &mut Vec<u8>) -> io::Result<()> {
    if bytes == *saved {
        return Ok(());
    }
    if saved.is_empty() {
        match fs::read(file) {
            Ok(old) => {
                serde_json::from_slice::<crate::Config>(&old).map_err(|e| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!(
                            "Автосохранение остановлено. Закройте программу и восстановите или переименуйте {} ({e})",
                            file.display()
                        ),
                    )
                })?;
                if old == bytes {
                    *saved = bytes;
                    return Ok(());
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
    }
    replace_file(file, &bytes)?;
    *saved = bytes;
    Ok(())
}

impl App {
    pub(super) fn persist(&mut self) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(&self.cfg)?;
        save_config(&path(), bytes, &mut self.saved)
    }
    pub(super) fn import_md(&mut self) {
        if self.worker.is_some() {
            return;
        }
        let result = (|| -> Result<Option<String>, String> {
            let Some(file) = choose(None)? else {
                return Ok(None);
            };
            let mut p = parse(
                &fs::read_to_string(file).map_err(|e| e.to_string())?,
                &self.db,
            )?;
            let name = p.name.clone();
            let mut n = 2;
            while self.cfg.plans.iter().any(|x| x.name == p.name) {
                p.name = format!("{name} ({n})");
                n += 1;
            }
            let msg = format!("Импортирован {}", p.name);
            let previous = self.cfg.current;
            self.cfg.current = self.cfg.plans.len();
            self.cfg.plans.push(p);
            if let Err(e) = self.persist() {
                self.cfg.plans.pop();
                self.cfg.current = previous;
                return Err(e.to_string());
            }
            self.capture = None;
            self.editing_area = None;
            if self.paused.is_none() {
                self.last_plan = None;
            }
            self.search = Default::default();
            Ok(Some(msg))
        })();
        if let Some(msg) = result.unwrap_or_else(Some) {
            self.message = msg
        }
    }
    pub(super) fn export_md(&mut self) {
        let p = &self.cfg.plans[self.cfg.current];
        match choose(Some(&p.name)) {
            Ok(Some(file)) => {
                self.message = match replace_file(&file, markdown(p).as_bytes()) {
                    Ok(()) => format!("Сохранено {}", file.display()),
                    Err(e) => e.to_string(),
                }
            }
            Err(e) => self.message = e,
            Ok(None) => {}
        }
    }
}
#[test]
fn markdown_preserves_name_and_tabs() {
    let db: Catalog = serde_json::from_str(include_str!("catalog.json")).unwrap();
    let mut p = Plan {
        name: "Мой пресет PC".into(),
        ..Default::default()
    };
    let tab = p.add_currency_tab();
    let id = p.add_currency(tab, 3);
    p.positions_mut(id, false).push((10, 20));
    p.exact = Some(db[&p.base].names[0].clone());
    p.annul = true;
    p.add_currency(tab, 9);
    p.open_slots[1] = [Some(1), None];
    p.unchecked_outputs.insert(7);
    let second = p.add_currency_tab();
    let other = p.add_currency(second, 3);
    p.positions_mut(other, false).push((10, 20));
    p.labels.insert(second, "Запас".into());
    let q = parse(&markdown(&p).replace('\n', "\r\n"), &db).unwrap();
    assert!(q.annul);
    assert_eq!(q.open_slots, p.open_slots);
    assert_eq!(q.name, p.name);
    assert_eq!(q.currency_slots(3), [(tab, (10, 20)), (second, (10, 20))]);
    assert_eq!(markdown(&q), markdown(&p));
}

#[test]
fn legacy_markdown_migrates_layout_once() {
    let db = serde_json::from_str(include_str!("catalog.json")).unwrap();
    let text = "\u{feff}# PoE Crafter\r\n``` JSON \r\n".to_owned()
        + r#"{
        "name":"Старый", "base":"Utility Flask","size":[1,2],"aug":true,
        "any":[true,true],"filters":{},"click":100,"tab":350,
        "points":[[],[[11,22]],[],[[33,44]],[],[],[],[]],
        "labels":{"1":"Сундук","3":"Сферы"},
        "areas":{"3":{"enabled":true,"bounds":[[0,0],[40,20]],"columns":2,"rows":1}},
        "excluded":{"3":[1]}
    }"# + "\r\n  ```\r\n";
    let p = parse(&text, &db).unwrap();
    assert_eq!(p.name, "Старый");
    let (&tab, card) = p.currency_tabs.first_key_value().unwrap();
    let id = card.items[0];
    assert_eq!(p.positions(tab, true), [(11, 22)]);
    assert_eq!(p.positions(id, false), [(33, 44)]);
    assert_eq!(p.labels[&tab], "Сундук");
    assert_eq!(p.labels[&id], "Сферы");
    assert!(p.area(id).valid() && !p.selected(id, 1));
    assert_eq!(markdown(&parse(&markdown(&p), &db).unwrap()), markdown(&p));
}

#[test]
fn rejects_broken_layouts_and_incomplete_blocks() {
    let db = serde_json::from_str(include_str!("catalog.json")).unwrap();
    for text in [
        "# title",
        "```json\n{}\n```",
        "```json\n{}",
        "```json\n{\n```",
    ] {
        assert!(parse(text, &db).is_err());
    }
    let reject = |p: Plan| assert!(parse(&markdown(&p), &db).is_err());
    let mut p = Plan::default();
    p.grid.columns = 0;
    reject(p);
    let mut p = Plan::default();
    p.grid.bounds = Some([(i32::MIN, 0), (i32::MAX, 20)]);
    reject(p);
    let mut p = Plan::default();
    p.excluded.entry(5).or_default().insert(144);
    reject(p);
    reject(Plan {
        exact: Some("unknown".into()),
        ..Default::default()
    });
    let mut p = Plan::default();
    p.unchecked_outputs.insert(6);
    reject(p);
    let mut p = Plan::default();
    let tab = p.add_currency_tab();
    let id = p.add_currency(tab, 3);
    p.currency_tabs.get_mut(&tab).unwrap().items.push(id);
    reject(p.clone());
    p.currency_tabs.clear();
    reject(p);
}

#[test]
fn autosave_keeps_unreadable_original_and_retries() {
    let dir = std::env::temp_dir().join(format!(
        "poe-presets-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let file = dir.join("test.json");
    let mut saved = vec![];
    let bytes = serde_json::to_vec(&crate::Config::default()).unwrap();
    fs::write(&file, b"{").unwrap();
    assert!(save_config(&file, bytes.clone(), &mut saved).is_err());
    assert!(saved.is_empty());
    assert_eq!(fs::read(&file).unwrap(), b"{");
    fs::write(&file, b"{}").unwrap();
    save_config(&file, bytes.clone(), &mut saved).unwrap();
    assert_eq!(saved, bytes);
    assert_eq!(fs::read(&file).unwrap(), bytes);
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}
