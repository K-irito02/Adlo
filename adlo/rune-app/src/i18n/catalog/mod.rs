//! Split translation catalog; `ENTRIES` from every domain is concatenated in lookup order.

mod browser;
mod changes;
mod files;
mod plugins;
mod settings;
mod shell;
mod shell_extra;
mod shell_extra2;
mod terminal;

pub(super) const CATALOGS: &[&[(&str, &str, &str)]] = &[
    shell::ENTRIES,
    shell_extra::ENTRIES,
    shell_extra2::ENTRIES,
    files::ENTRIES,
    changes::ENTRIES,
    terminal::ENTRIES,
    browser::ENTRIES,
    plugins::ENTRIES,
    settings::ENTRIES,
];
