use std::time::Instant;

use teloxide::{Bot, types::Message};

use super::HandlerResult;
use crate::{app::App, telegram};

const HELP: &str = "aw_devops_bot — root shell на VPS.\n\
\n\
/start, /help — справка\n\
/login <пароль> — разблокировать (или просто пришлите пароль)\n\
/lock — заблокировать\n\
\n\
В разблокированном состоянии любой другой текст выполняется как bash от root в /root. \
Лимит: 10 минут, 20 МиБ вывода.";

pub async fn start(bot: &Bot, message: &Message, app: &App) -> HandlerResult {
    send_help(bot, message, app).await
}

pub async fn help(bot: &Bot, message: &Message, app: &App) -> HandlerResult {
    send_help(bot, message, app).await
}

async fn send_help(bot: &Bot, message: &Message, app: &App) -> HandlerResult {
    let status = if app.unlocked(Instant::now()) {
        "разблокирован"
    } else {
        "заблокирован"
    };
    telegram::send_text(bot, message.chat.id, format!("{HELP}\n\nСтатус: {status}.")).await?;
    Ok(())
}

pub async fn lock(bot: &Bot, message: &Message, app: &App) -> HandlerResult {
    app.session.lock();
    telegram::send_text(bot, message.chat.id, "Заблокировано.".to_string()).await?;
    Ok(())
}

pub async fn login(
    bot: &Bot,
    message: &Message,
    app: &App,
    password: Option<&str>,
) -> HandlerResult {
    let Some(password) = password else {
        let status = if app.unlocked(Instant::now()) {
            "разблокирован"
        } else {
            "заблокирован"
        };
        telegram::send_text(
            bot,
            message.chat.id,
            format!("Использование: /login <пароль>\n\nСтатус: {status}."),
        )
        .await?;
        return Ok(());
    };

    try_password(bot, message, app, password, "Неверный пароль.").await
}

/// Plain text received while the bot is locked is treated as a password attempt.
pub async fn password_attempt(
    bot: &Bot,
    message: &Message,
    app: &App,
    password: &str,
) -> HandlerResult {
    try_password(
        bot,
        message,
        app,
        password,
        "Неверный пароль. Отправьте /login <пароль> или просто пароль.",
    )
    .await
}

async fn try_password(
    bot: &Bot,
    message: &Message,
    app: &App,
    password: &str,
    wrong_password: &str,
) -> HandlerResult {
    if app.authenticate(password) {
        app.session.login(Instant::now());
        telegram::delete_best_effort(bot, message.chat.id, message.id).await;
        let minutes = app.session_ttl.as_secs() / 60;
        telegram::send_text(
            bot,
            message.chat.id,
            format!("Разблокировано на {minutes} мин."),
        )
        .await?;
    } else {
        telegram::send_text(bot, message.chat.id, wrong_password.to_string()).await?;
    }
    Ok(())
}
