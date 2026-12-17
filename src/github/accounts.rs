#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub host: String,
    pub login: String,
    pub active: bool,
}

/// Some supported gh versions do not have JSON output for auth status.
/// Discard everything except known identity fields, including token lines.
pub fn parse(output: &str) -> Vec<Account> {
    let mut accounts: Vec<Account> = Vec::new();
    let mut current = None;
    for line in output.lines() {
        let line = line.trim().trim_start_matches(['✓', '✔', '-']).trim_start();
        if let Some(value) = line.strip_prefix("Active account: ") {
            if let Some(account) = current.take().and_then(|i: usize| accounts.get_mut(i)) {
                account.active = value == "true";
            }
            continue;
        }
        let Some(detail) = line.strip_prefix("Logged in to ") else {
            continue;
        };
        current = None;
        let mut words = detail.split_whitespace();
        let (Some(host), Some(kind @ ("as" | "account")), Some(login)) =
            (words.next(), words.next(), words.next())
        else {
            continue;
        };
        if host.starts_with('-')
            || !host
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
            || login.starts_with('-')
            || !login
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
        {
            continue;
        }
        current = Some(accounts.len());
        accounts.push(Account {
            host: host.into(),
            login: login.into(),
            active: kind == "as",
        });
    }
    accounts
}
