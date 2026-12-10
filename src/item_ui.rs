use super::*;
use std::collections::BTreeMap;

fn family(key: &str) -> &str {
    match key {
        "Low Tier (1-5)" | "Mid Tier (6-10)" | "Top Tier (11-16)" => key,
        "Bone Ring" | "Unset Ring" | "Breach Ring" => "Ring",
        "Convoking Wand" => "Wand",
        "Bone Spirit Shield" => "Shield",
        _ => key.split_once(" (").map_or(key, |v| v.0),
    }
}
fn dimensions(key: &str, category: &str) -> [u8; 2] {
    match family(key) {
        "Body Armour" => [2, 3],
        "Helmet" | "Boots" | "Gloves" | "Shield" | "Quiver" => [2, 2],
        "Bow" | "Staff" | "Warstaff" | "Two Hand Axe" | "Two Hand Mace" | "Two Hand Sword" => {
            [2, 4]
        }
        "Wand" | "Claw" | "Dagger" | "Rune Dagger" | "Sceptre" | "One Hand Axe"
        | "One Hand Sword" | "One Hand Mace" => [1, 3],
        "Thrusting One Hand Sword" => [1, 4],
        "Belt" => [2, 1],
        _ if category == "Flask" => [1, 2],
        _ => [1, 1],
    }
}
fn choose<T: Clone + PartialEq>(
    ui: &mut Ui,
    id: &str,
    label: &str,
    width: f32,
    selected: &T,
    options: &[(T, String, String)],
    en: bool,
) -> Option<T> {
    let key = ui.make_persistent_id(("search", id));
    let mut result = None;
    let popup = ComboBox::from_id_salt(id)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .width(width)
        .truncate()
        .selected_text(label)
        .show_ui(ui, |ui| {
            let old = ui.data(|d| d.get_temp::<String>(key));
            let mut query = old.clone().unwrap_or_default();
            let field = ui.add(
                TextEdit::singleline(&mut query)
                    .hint_text(tr(en, "Поиск", "Search"))
                    .desired_width(190.),
            );
            if old.is_none() {
                field.request_focus()
            }
            let lower = query.to_lowercase();
            let mut found = false;
            for (value, title, terms) in options {
                if !lower.is_empty() {
                    let hay = format!("{title} {terms}").to_lowercase();
                    if !lower.split_whitespace().all(|word| hay.contains(word)) {
                        continue;
                    }
                }
                if ui.selectable_label(value == selected, title).clicked()
                    || (!found && field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                {
                    result = Some(value.clone());
                    ui.memory_mut(|m| m.close_popup());
                }
                found = true;
            }
            if !found {
                muted(ui, tr(en, "Нет совпадений", "No matches"));
            }
            ui.data_mut(|d| d.insert_temp(key, query));
        });
    if popup.inner.is_none() {
        ui.data_mut(|d| d.remove::<String>(key));
    }
    result
}
pub(super) fn picker(ui: &mut Ui, db: &Catalog, plan: &mut Plan, en: bool) -> bool {
    let old = (plan.base.clone(), plan.exact.clone());
    let mut category = db[&plan.base].category.clone();
    let categories: Vec<_> = ["Flask", "Item", "Jewel", "Map"]
        .into_iter()
        .filter(|&c| db.values().any(|b| b.category == c))
        .map(|c| (c.to_owned(), category_name(c, en).to_owned(), c.to_owned()))
        .collect();
    if let Some(value) = choose(
        ui,
        "category",
        category_name(&category, en),
        86.,
        &category,
        &categories,
        en,
    ) && value != category
    {
        category = value;
        plan.base = if category == "Flask" && db.contains_key("Utility Flask") {
            "Utility Flask".into()
        } else {
            db.iter()
                .find(|(_, b)| b.category == category)
                .unwrap()
                .0
                .clone()
        };
        plan.exact = None;
    }
    let mut families = BTreeMap::<&str, Vec<&str>>::new();
    for (key, _) in db.iter().filter(|(_, b)| b.category == category) {
        families.entry(family(key)).or_default().push(key);
    }
    let options: Vec<_> = families
        .iter()
        .map(|(&f, keys)| {
            (
                f.to_owned(),
                f.to_owned(),
                keys.iter()
                    .map(|k| format!("{k} {}", db[*k].names.join(" ")))
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        })
        .collect();
    let current = family(&plan.base).to_owned();
    if let Some(value) = choose(ui, "family", &current, 123., &current, &options, en)
        && value != current
    {
        plan.base = if db.contains_key(&value) {
            value
        } else {
            families[value.as_str()][0].into()
        };
        plan.exact = None;
    }
    let f = family(&plan.base).to_owned();
    let keys = &families[f.as_str()];
    let combined = matches!(f.as_str(), "Ring" | "Wand");
    if keys.len() > 1 && !combined {
        let variants: Vec<_> = keys
            .iter()
            .map(|&k| {
                let label = k
                    .strip_prefix(&format!("{f} ("))
                    .and_then(|v| v.strip_suffix(')'))
                    .unwrap_or(k);
                (k.to_owned(), label.to_owned(), k.to_owned())
            })
            .collect();
        let label = &variants.iter().find(|o| o.0 == plan.base).unwrap().1;
        if let Some(key) = choose(ui, "attribute", label, 94., &plan.base, &variants, en)
            && key != plan.base
        {
            plan.base = key;
            plan.exact = None;
        }
    }
    let mut options = vec![];
    let mut names = vec![];
    for &key in keys {
        if !combined && key != plan.base {
            continue;
        }
        let group = match key {
            "Wand" => tr(en, "Обычные жезлы", "Regular wands"),
            "Convoking Wand" => tr(en, "Жезлы приспешников", "Minion wands"),
            _ => key,
        };
        let any = tr(en, "Любая база", "Any base");
        let label = if combined {
            format!("{group} · {any}")
        } else {
            any.into()
        };
        options.push(((key.to_owned(), None), label, String::new()));
        for name in &db[key].names {
            names.push((
                (key.to_owned(), Some(name.clone())),
                name.clone(),
                group.to_owned(),
            ));
        }
    }
    names.sort_by(|a, b| a.1.cmp(&b.1));
    options.extend(names);
    let value = (plan.base.clone(), plan.exact.clone());
    let label = options
        .iter()
        .find(|o| o.0 == value)
        .map_or("—", |o| o.1.as_str());
    if options.len() > 1
        && let Some((key, name)) = choose(ui, "exact", label, 166., &value, &options, en)
    {
        plan.base = key;
        plan.exact = name;
    }
    if old.0 != plan.base {
        plan.size = dimensions(&plan.base, &category);
        plan.filters.clear();
    }
    old != (plan.base.clone(), plan.exact.clone())
}
#[test]
fn groups_keep_distinct_catalog_keys() {
    assert_eq!(family("Body Armour (DEX/INT)"), "Body Armour");
    assert_eq!(family("Convoking Wand"), "Wand");
    assert_eq!(family("Bone Ring"), "Ring");
    assert_eq!(dimensions("Body Armour (DEX/INT)", "Item"), [2, 3]);
}

#[test]
fn search_selects_matching_base_with_enter() {
    let ctx = Context::default();
    let options = vec![
        (0, "Bone Ring".into(), String::new()),
        (1, "Helical Ring".into(), String::new()),
    ];
    let mut selected = None;
    let mut frame = |events| {
        let _ = ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    if let Some(value) = choose(ui, "test", "Ring", 150., &0, &options, true) {
                        selected = Some(value)
                    }
                });
            },
        );
    };
    frame(vec![]);
    let pos = pos2(40., 18.);
    for pressed in [true, false] {
        frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]);
    }
    frame(vec![]);
    frame(vec![Event::Text("helic".into())]);
    frame(vec![Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    assert_eq!(selected, Some(1));
}
