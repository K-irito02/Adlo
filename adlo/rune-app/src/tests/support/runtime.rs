use crate::app::state::AppState;
use crate::view;

pub(crate) fn runtime(state: AppState, width: f32, height: f32) -> rune::Runtime<AppState> {
    let mut rt = rune::Runtime::new(state, view, (width, height), rune::Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

pub(crate) fn click(rt: &mut rune::Runtime<AppState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing key {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}

pub(crate) fn rect(rt: &rune::Runtime<AppState>, key: &str) -> [f32; 4] {
    rt.presented(key)
        .unwrap_or_else(|| panic!("no presented rect for {key}"))
        .0
}

pub(crate) fn a11y_node<'a>(tree: &'a rune::a11y::TreeUpdate, key: &str) -> &'a rune::a11y::Node {
    &tree
        .nodes
        .iter()
        .find(|(_, node)| node.author_id() == Some(key))
        .unwrap_or_else(|| panic!("missing accessibility node {key}"))
        .1
}

pub(crate) fn focus(rt: &mut rune::Runtime<AppState>, key: &str) {
    rt.update(|_, tx| tx.focus(key, true));
    rt.frame(0.0);
}

pub(crate) fn press(rt: &mut rune::Runtime<AppState>, key: rune::Key) {
    rt.key(rune::KeyEvent {
        key,
        mods: rune::Mods::default(),
    });
    rt.frame(0.0);
}

pub(crate) fn focused_key(rt: &rune::Runtime<AppState>) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|element| element.focused)
        .and_then(|element| element.key)
}

pub(crate) fn right_click(rt: &mut rune::Runtime<AppState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing key {key}"));
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.0);
}
