use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use aw_devops_bot::{
    app::App,
    handlers::{self, HandlerError},
    shell::ShellConfig,
};
use teloxide::{dptree::deps, error_handlers::IgnoringErrorHandler};
use teloxide_tests::{
    IntoUpdate, MockBot, MockGroupChat, MockMessageDice, MockMessageText, MockPrivateChat, MockUser,
};

const ADMIN_ID: i64 = 12_345_678;
const PASSWORD: &str = "0123456789abcdef";

fn shell_config() -> ShellConfig {
    ShellConfig {
        cwd: std::env::temp_dir(),
        home: std::env::temp_dir(),
        ..ShellConfig::default()
    }
}

fn app(unlocked: bool) -> Arc<App> {
    let app = Arc::new(App::new(
        ADMIN_ID,
        PASSWORD.to_string(),
        Duration::from_secs(30 * 60),
        shell_config(),
    ));
    if unlocked {
        app.session.login(Instant::now());
    }
    app
}

fn mock_bot<T: IntoUpdate>(update: T, app: &Arc<App>) -> MockBot<HandlerError, ()> {
    let mut bot =
        MockBot::new_with_distribution_function(update, handlers::handler_tree(), |_| None::<()>);
    bot.dependencies(deps![app.clone()]);
    bot.error_handler(IgnoringErrorHandler::new());
    bot
}

fn marker_path() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "aw-devops-bot-handler-{}-{}.marker",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

fn text_of(bot: &MockBot<HandlerError, ()>) -> Vec<String> {
    bot.get_responses()
        .sent_messages_text
        .iter()
        .map(|message| message.message.text().unwrap_or_default().to_string())
        .collect()
}

#[tokio::test]
async fn foreign_user_is_silently_dropped() {
    let app = app(true);
    let marker = marker_path();
    let message = MockMessageText::new()
        .text(format!("touch {}", marker.display()))
        .from(MockUser::new().id(999).build())
        .chat(MockPrivateChat::new().id(999).build());

    let mut bot = mock_bot(message, &app);
    bot.dispatch().await;

    assert!(bot.get_responses().sent_messages.is_empty());
    assert!(!marker.exists());
}

#[tokio::test]
async fn group_message_is_silently_dropped() {
    let app = app(true);
    let marker = marker_path();
    let message = MockMessageText::new()
        .text(format!("touch {}", marker.display()))
        .chat(MockGroupChat::new().id(-100_123_456).build());

    let mut bot = mock_bot(message, &app);
    bot.dispatch().await;

    assert!(bot.get_responses().sent_messages.is_empty());
    assert!(!marker.exists());
}

#[tokio::test]
async fn non_text_message_is_silently_dropped() {
    let app = app(true);
    let mut bot = mock_bot(MockMessageDice::new(), &app);
    bot.dispatch().await;

    assert!(bot.get_responses().sent_messages.is_empty());
}

#[tokio::test]
async fn locked_command_asks_for_password() {
    let app = app(false);
    let mut bot = mock_bot(MockMessageText::new().text("echo hello"), &app);
    bot.dispatch().await;

    let texts = text_of(&bot);
    assert_eq!(texts.len(), 1);
    assert!(texts[0].contains("Неверный пароль"));
    assert!(!app.unlocked(Instant::now()));
}

#[tokio::test]
async fn plain_text_password_unlocks_and_deletes_the_password_message() {
    let app = app(false);
    let mut bot = mock_bot(MockMessageText::new().text(PASSWORD), &app);
    bot.dispatch().await;

    let texts = text_of(&bot);
    assert_eq!(texts.len(), 1);
    assert!(texts[0].contains("Разблокировано"));
    assert!(app.unlocked(Instant::now()));

    let responses = bot.get_responses();
    assert_eq!(responses.deleted_messages.len(), 1);
    assert_eq!(responses.deleted_messages[0].bot_request.message_id, 1);
}

#[tokio::test]
async fn login_command_unlocks_and_deletes_the_password_message() {
    let app = app(false);
    let mut bot = mock_bot(
        MockMessageText::new().text(format!("/login {PASSWORD}")),
        &app,
    );
    bot.dispatch().await;

    let texts = text_of(&bot);
    assert_eq!(texts.len(), 1);
    assert!(texts[0].contains("Разблокировано"));
    assert!(app.unlocked(Instant::now()));
    assert_eq!(bot.get_responses().deleted_messages.len(), 1);
}

#[tokio::test]
async fn login_without_password_only_shows_usage() {
    let app = app(false);
    let mut bot = mock_bot(MockMessageText::new().text("/login"), &app);
    bot.dispatch().await;

    let texts = text_of(&bot);
    assert_eq!(texts.len(), 1);
    assert!(texts[0].contains("Использование: /login"));
    assert!(!app.unlocked(Instant::now()));
}

#[tokio::test]
async fn wrong_password_neither_opens_nor_closes_the_session() {
    let locked = app(false);
    let mut bot = mock_bot(MockMessageText::new().text("not-the-password"), &locked);
    bot.dispatch().await;
    assert!(!locked.unlocked(Instant::now()));
    drop(bot);

    let unlocked = app(true);
    let mut bot = mock_bot(
        MockMessageText::new().text("/login wrong-password"),
        &unlocked,
    );
    bot.dispatch().await;
    assert!(unlocked.unlocked(Instant::now()));
}

#[tokio::test]
async fn lock_command_clears_the_session_immediately() {
    let app = app(true);
    let mut bot = mock_bot(MockMessageText::new().text("/lock"), &app);
    bot.dispatch().await;

    assert!(!app.unlocked(Instant::now()));
    assert!(text_of(&bot)[0].contains("Заблокировано"));
}

#[tokio::test]
async fn short_shell_output_is_sent_as_text() {
    let app = app(true);
    let mut bot = mock_bot(MockMessageText::new().text("printf 'hello'"), &app);
    bot.dispatch().await;

    let texts = text_of(&bot);
    assert_eq!(texts.len(), 1);
    assert!(texts[0].contains("exit 0"));
    assert!(texts[0].ends_with("\n\nhello"));
    assert!(bot.get_responses().sent_messages_document.is_empty());
}

#[tokio::test]
async fn long_shell_output_is_sent_as_a_log_document() {
    let app = app(true);
    let mut bot = mock_bot(
        MockMessageText::new().text("printf 'a%.0s' {1..4001}"),
        &app,
    );
    bot.dispatch().await;

    let responses = bot.get_responses();
    assert!(responses.sent_messages_text.is_empty());
    assert_eq!(responses.sent_messages_document.len(), 1);
    assert_eq!(
        responses.sent_messages_document[0].bot_request.file_name,
        "command-1.log"
    );
    assert!(
        responses.sent_messages_document[0]
            .bot_request
            .caption
            .as_deref()
            .unwrap()
            .contains("exit 0")
    );
}

#[tokio::test]
async fn a_second_command_while_busy_is_refused() {
    let app = app(true);
    let updates = vec![
        MockMessageText::new().text("sleep 0.4"),
        MockMessageText::new().text("sleep 0.4"),
    ];
    let mut bot = mock_bot(updates, &app);
    bot.dispatch().await;

    let texts = text_of(&bot);
    assert_eq!(texts.len(), 2);
    assert!(texts.iter().any(|text| text.contains("Занято")));
    assert!(texts.iter().any(|text| text.contains("exit 0")));
    assert!(!app.is_busy());
}

#[tokio::test]
async fn running_command_finishes_after_lock() {
    let app = app(true);
    let app_for_lock = app.clone();
    let lock_task = tokio::spawn(async move {
        let deadline = Instant::now() + Duration::from_secs(2);
        while !app_for_lock.is_busy() {
            assert!(Instant::now() < deadline, "command did not start");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        app_for_lock.session.lock();
    });

    let mut bot = mock_bot(MockMessageText::new().text("sleep 0.4"), &app);
    bot.dispatch().await;
    lock_task.await.unwrap();

    assert!(!app.unlocked(Instant::now()));
    assert!(!app.is_busy());
    let texts = text_of(&bot);
    assert_eq!(texts.len(), 1);
    assert!(texts[0].contains("exit 0"));
    assert!(!texts[0].contains("Неверный пароль"));
}
