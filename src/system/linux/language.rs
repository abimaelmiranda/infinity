/// A primeira variável preenchida é a que vale.
pub fn code() -> String {
    let wanted = ["LC_ALL", "LC_MESSAGES", "LANG"];
    wanted.iter().filter_map(|name| std::env::var(name).ok()).find(|code| !code.is_empty()).unwrap_or_default()
}
