use dioxus::prelude::*;
use std::collections::HashMap;

use crate::{
    i18n::{t, Language},
    seo::{admin_seo, apply_seo},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AccessLevel {
    Full,
    ReadOnly,
    Suspended,
}

impl AccessLevel {
    fn label(&self) -> &'static str {
        match self {
            AccessLevel::Full => "Full",
            AccessLevel::ReadOnly => "Read-only",
            AccessLevel::Suspended => "Suspended",
        }
    }

    fn badge_class(&self) -> &'static str {
        match self {
            AccessLevel::Full => "badge badge-success",
            AccessLevel::ReadOnly => "badge badge-info",
            AccessLevel::Suspended => "badge badge-danger",
        }
    }

    fn cycle(&self) -> Self {
        match self {
            AccessLevel::Full => AccessLevel::ReadOnly,
            AccessLevel::ReadOnly => AccessLevel::Suspended,
            AccessLevel::Suspended => AccessLevel::Full,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct AdminUser {
    id: &'static str,
    name: &'static str,
    email: &'static str,
    role: &'static str,
    access: AccessLevel,
    active_bots: usize,
    flagged: bool,
    last_seen: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
struct BotSession {
    id: &'static str,
    name: &'static str,
    status: &'static str,
    risk_score: u8,
}

#[component]
pub fn AdminPage(lang: Language) -> Element {
    let language = lang;
    let seo_content = admin_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let users = use_signal(seed_users);
    let bot_sessions = use_signal(seed_bot_sessions);
    let audit_log = use_signal(seed_audit_log);
    let selected_user = use_signal(|| users.read().first().map(|u| u.id.to_string()));

    let total_users = users.read().len();
    let locked_accounts = users.read().iter().filter(|u| u.access == AccessLevel::Suspended).count();
    let total_bots: usize = bot_sessions
        .read()
        .values()
        .map(|sessions| sessions.len())
        .sum();

    let push_audit = {
        to_owned![audit_log];
        move |entry: String| {
            let mut log = audit_log.write();
            log.insert(0, entry);
            if log.len() > 20 {
                log.pop();
            }
        }
    };

    let cycle_access = {
        to_owned![users, push_audit];
        move |user_id: String| {
            let mut list = users.write();
            if let Some(user) = list.iter_mut().find(|u| u.id == user_id) {
                user.access = user.access.cycle();
                push_audit(format!("{} -> access set to {}", user.name, user.access.label()));
            }
        }
    };

    let suspend_user = {
        to_owned![users, push_audit];
        move |user_id: String| {
            let mut list = users.write();
            if let Some(user) = list.iter_mut().find(|u| u.id == user_id) {
                user.access = AccessLevel::Suspended;
                user.flagged = true;
                push_audit(format!("{} suspended and flagged", user.name));
            }
        }
    };

    let promote_user = {
        to_owned![users, push_audit];
        move |user_id: String| {
            let mut list = users.write();
            if let Some(user) = list.iter_mut().find(|u| u.id == user_id) {
                user.role = "Admin";
                user.access = AccessLevel::Full;
                push_audit(format!("{} promoted to Admin", user.name));
            }
        }
    };

    let terminate_bot = {
        to_owned![bot_sessions, push_audit];
        move |user_id: String, bot_id: String| {
            let mut sessions = bot_sessions.write();
            if let Some(list) = sessions.get_mut(&user_id) {
                list.retain(|b| b.id != bot_id);
                push_audit(format!("Terminated bot {} for user {}", bot_id, user_id));
            }
        }
    };

    let terminate_all_bots = {
        to_owned![bot_sessions, push_audit];
        move |user_id: String| {
            let mut sessions = bot_sessions.write();
            if let Some(list) = sessions.get_mut(&user_id) {
                let count = list.len();
                list.clear();
                push_audit(format!("Terminated {} bot sessions for {}", count, user_id));
            }
        }
    };

    let selected = selected_user.read().clone();
    let selected_user_data = selected
        .as_ref()
        .and_then(|id| users.read().iter().find(|u| u.id == id).cloned());
    let selected_sessions = {
        let sessions = bot_sessions.read();
        selected
            .as_ref()
            .and_then(|id| sessions.get(id).cloned())
            .unwrap_or_default()
    };

    rsx! {
        div { class: "container", style: "padding: 2rem 0 3rem;",
            div { style: "display: flex; align-items: center; justify-content: space-between; margin-bottom: 1.5rem;",
                div {
                    h1 { style: "color: var(--text-light); font-weight: 700; margin: 0;", { t(language, "admin.title") } }
                    p { style: "color: var(--text-muted); margin: 0.25rem 0 0;", { t(language, "admin.subtitle") } }
                }
                div { style: "display: flex; gap: 0.5rem;",
                    span { class: "badge badge-warning", "SOC2-ready" }
                    span { class: "badge badge-success", "SSO + MFA enforced" }
                }
            }

            div { class: "row",
                div { class: "col-md-4 col-sm-6 mb-3",
                    div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        span { style: "color: var(--text-muted); font-size: 0.9rem;", { t(language, "admin.stat.users") } }
                        h3 { style: "color: var(--accent-green); margin: 0.25rem 0 0;", "{total_users}" }
                        small { style: "color: var(--text-muted);", "Provisioned accounts" }
                    }
                }
                div { class: "col-md-4 col-sm-6 mb-3",
                    div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        span { style: "color: var(--text-muted); font-size: 0.9rem;", { t(language, "admin.stat.locked") } }
                        h3 { style: "color: #ff8b8b; margin: 0.25rem 0 0;", "{locked_accounts}" }
                        small { style: "color: var(--text-muted);", "Auto-lock after 3 failed logins" }
                    }
                }
                div { class: "col-md-4 col-sm-6 mb-3",
                    div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        span { style: "color: var(--text-muted); font-size: 0.9rem;", { t(language, "admin.stat.bot_sessions") } }
                        h3 { style: "color: var(--accent-green); margin: 0.25rem 0 0;", "{total_bots}" }
                        small { style: "color: var(--text-muted);", "Live trading processes" }
                    }
                }
            }

            div { class: "row", style: "margin-top: 1rem;",
                div { class: "col-lg-7 mb-4",
                    div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        div { style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 0.75rem;",
                            h4 { style: "color: var(--text-light); margin: 0;", { t(language, "admin.section.access") } }
                            span { style: "color: var(--text-muted); font-size: 0.9rem;", "{total_users} users" }
                        }
                        div { style: "overflow-x: auto;",
                            table { class: "table table-dark table-striped", style: "margin: 0;",
                                thead {
                                    tr {
                                        th { "Name" }
                                        th { "Role" }
                                        th { "Access" }
                                        th { "Bots" }
                                        th { "Actions" }
                                    }
                                }
                                tbody {
                                    for user in users.read().iter() {
                                        tr {
                                            onclick: {
                                                let id = user.id.to_string();
                                                to_owned![selected_user];
                                                move |_| selected_user.set(Some(id.clone()))
                                            },
                                            style: "cursor: pointer;",
                                            td { strong { "{user.name}" } br {} small { style: "color: var(--text-muted);", "{user.email}" } }
                                            td { span { class: "badge badge-secondary", "{user.role}" } }
                                            td {
                                                span { class: user.access.badge_class(), "{user.access.label()}" }
                                                if user.flagged {
                                                    span { class: "badge badge-warning ml-2", "Flagged" }
                                                }
                                            }
                                            td { "{user.active_bots}" }
                                            td {
                                                div { class: "btn-group btn-group-sm", role: "group",
                                                    button {
                                                        class: "btn btn-outline-light",
                                                        onclick: {
                                                            let id = user.id.to_string();
                                                            to_owned![cycle_access];
                                                            move |evt| { evt.stop_propagation(); cycle_access(id.clone()); }
                                                        },
                                                        { t(language, "admin.action.cycle_access") }
                                                    }
                                                    button {
                                                        class: "btn btn-outline-warning",
                                                        onclick: {
                                                            let id = user.id.to_string();
                                                            to_owned![suspend_user];
                                                            move |evt| { evt.stop_propagation(); suspend_user(id.clone()); }
                                                        },
                                                        { t(language, "admin.action.suspend") }
                                                    }
                                                    button {
                                                        class: "btn btn-outline-success",
                                                        onclick: {
                                                            let id = user.id.to_string();
                                                            to_owned![promote_user];
                                                            move |evt| { evt.stop_propagation(); promote_user(id.clone()); }
                                                        },
                                                        { t(language, "admin.action.promote") }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "col-lg-5 mb-4",
                    div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                        h4 { style: "color: var(--text-light); margin: 0 0 0.75rem;", { t(language, "admin.section.bots") } }
                        match selected_user_data {
                            Some(user) => rsx! {
                                div {
                                    div { style: "display: flex; justify-content: space-between; align-items: center;",
                                        div {
                                            strong { style: "color: var(--text-light);", "{user.name}" }
                                            p { style: "color: var(--text-muted); margin: 0;", "Last seen {user.last_seen}" }
                                        }
                                        button {
                                            class: "btn btn-outline-danger btn-sm",
                                            onclick: {
                                                let id = user.id.to_string();
                                                to_owned![terminate_all_bots];
                                                move |_| terminate_all_bots(id.clone())
                                            },
                                            { t(language, "admin.action.terminate_all") }
                                        }
                                    }
                                    div { style: "margin-top: 0.75rem; display: flex; flex-direction: column; gap: 0.5rem;",
                                        if selected_sessions.is_empty() {
                                            div { style: "color: var(--text-muted);", "No live bots for this user." }
                                        } else {
                                            for session in selected_sessions.iter() {
                                                div { style: "display: flex; justify-content: space-between; align-items: center; background: rgba(255,255,255,0.03); border: 1px solid var(--border-color); border-radius: 8px; padding: 0.75rem;",
                                                    div {
                                                        div { style: "color: var(--text-light); font-weight: 600;", "{session.name}" }
                                                        div { style: "color: var(--text-muted); font-size: 0.9rem;", "Risk {session.risk_score} • {session.status}" }
                                                    }
                                                    button {
                                                        class: "btn btn-outline-danger btn-sm",
                                                        onclick: {
                                                            let user_id = user.id.to_string();
                                                            let bot_id = session.id.to_string();
                                                            to_owned![terminate_bot];
                                                            move |_| terminate_bot(user_id.clone(), bot_id.clone())
                                                        },
                                                        { t(language, "admin.action.terminate_bot") }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            },
                            None => rsx! {
                                p { style: "color: var(--text-muted); margin: 0;", "Select a user to manage bot sessions." }
                            },
                        }
                    }
                }
            }

            div { class: "card", style: "background: var(--primary-dark); padding: 1rem; border: 1px solid var(--border-color);",
                h4 { style: "color: var(--text-light); margin: 0 0 0.75rem;", { t(language, "admin.section.audit") } }
                if audit_log.read().is_empty() {
                    p { style: "color: var(--text-muted); margin: 0;", { t(language, "admin.audit.empty") } }
                } else {
                    ul { style: "list-style: none; padding: 0; margin: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 0.75rem;",
                        for entry in audit_log.read().iter() {
                            li { style: "background: rgba(255,255,255,0.03); border: 1px solid var(--border-color); border-radius: 8px; padding: 0.75rem; color: var(--text-light);",
                                i { class: "fas fa-shield-alt", style: "margin-right: 0.5rem; color: var(--accent-green);" }
                                "{entry}"
                            }
                        }
                    }
                }
            }
        }
    }
}

fn seed_users() -> Vec<AdminUser> {
    vec![
        AdminUser {
            id: "u-101",
            name: "Ava Li",
            email: "ava.li@kairos.ai",
            role: "Admin",
            access: AccessLevel::Full,
            active_bots: 4,
            flagged: false,
            last_seen: "3m ago",
        },
        AdminUser {
            id: "u-102",
            name: "Marcus Silva",
            email: "marcus@contoso.io",
            role: "Manager",
            access: AccessLevel::ReadOnly,
            active_bots: 2,
            flagged: false,
            last_seen: "12m ago",
        },
        AdminUser {
            id: "u-103",
            name: "Priya Nair",
            email: "priya@venture.capital",
            role: "Trader",
            access: AccessLevel::Suspended,
            active_bots: 1,
            flagged: true,
            last_seen: "1h ago",
        },
        AdminUser {
            id: "u-104",
            name: "Diego Alvarez",
            email: "diego@markets.tech",
            role: "Analyst",
            access: AccessLevel::Full,
            active_bots: 3,
            flagged: false,
            last_seen: "4m ago",
        },
    ]
}

fn seed_bot_sessions() -> HashMap<String, Vec<BotSession>> {
    let mut map = HashMap::new();
    map.insert(
        "u-101".to_string(),
        vec![
            BotSession { id: "b-501", name: "BTC/USDT Scalper", status: "Live", risk_score: 18 },
            BotSession { id: "b-502", name: "ETH Swing", status: "Cooling down", risk_score: 24 },
            BotSession { id: "b-503", name: "SOL Momentum", status: "Live", risk_score: 30 },
            BotSession { id: "b-504", name: "Arb Matrix", status: "Live", risk_score: 12 },
        ],
    );
    map.insert(
        "u-102".to_string(),
        vec![
            BotSession { id: "b-601", name: "BTC Grid", status: "Paused", risk_score: 10 },
            BotSession { id: "b-602", name: "ETH Trend", status: "Live", risk_score: 22 },
        ],
    );
    map.insert(
        "u-103".to_string(),
        vec![BotSession { id: "b-701", name: "BNB Breakout", status: "Frozen by admin", risk_score: 35 }],
    );
    map.insert(
        "u-104".to_string(),
        vec![
            BotSession { id: "b-801", name: "ATOM Hedge", status: "Live", risk_score: 16 },
            BotSession { id: "b-802", name: "AVAX Scout", status: "Live", risk_score: 21 },
            BotSession { id: "b-803", name: "SOL Scalper", status: "Cooling down", risk_score: 19 },
        ],
    );
    map
}

fn seed_audit_log() -> Vec<String> {
    vec![
        "MFA reset approved for u-102".to_string(),
        "API key rotated for u-101".to_string(),
        "KYC revalidation requested for u-103".to_string(),
        "Permissions synced with IAM provider".to_string(),
    ]
}
