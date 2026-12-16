use laravel::auth::{Auth, Authenticatable, RememberToken};
use laravel::foundation::ApplicationBuilder;
use laravel::hash::{Password, PasswordHash};
use laravel::http::UploadedFile;
use laravel::model::{self, create, model};
use laravel::prelude::*;
use laravel::storage::{self, FileResponse};
use laravel::time::Timestamp;
use laravel::view::View;

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
    pub email: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Score {
    pub id: u64,
    pub user_id: u64,
    pub path: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing.web(routes);
        })
}

fn routes(route: &mut Router) {
    route.get("/login", login_form);
    route.post("/login", login);
    route.post("/logout", logout);
    route.get("/", library);
    route.post("/scores", upload);
    route.get("/scores/{id}", download);
}

#[laravel::auth::page(login)]
async fn login_form() -> View {
    view("login", ())
}

#[laravel::input]
#[validate(anyone)]
struct Login {
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
}

async fn login(auth: Auth<User>, form: Valid<Login>) -> laravel::Result<Redirect> {
    auth.attempt(&form.email, &form.password).await?;
    Ok(Redirect::to("/"))
}

async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;
    Ok(Redirect::to("/login"))
}

async fn library(user: Authenticated<User>) -> laravel::Result<View> {
    let scores = Score::query()
        .filter(Score::user_id.eq(user.id))
        .get()
        .await?;
    Ok(view("library", data! { scores }))
}

#[laravel::input]
#[validate(authenticated)]
struct Upload {
    #[validate(required, extensions("musicxml"), max_kilobytes(1024))]
    score: UploadedFile,
}

async fn upload(
    user: Authenticated<User>,
    Valid(form): Valid<Upload>,
) -> laravel::Result<Redirect> {
    let path = form.score.store("scores").disk("local").await?;
    if let Err(error) = create!(Score {
        user_id: user.id,
        path: path.clone()
    })
    .await
    {
        storage::disk("local")?.delete(&path).await?;
        return Err(error.into());
    }
    Ok(Redirect::to("/"))
}

async fn download(
    user: Authenticated<User>,
    Params(id): Params<u64>,
) -> laravel::Result<FileResponse> {
    let score = Score::query()
        .filter(Score::id.eq(id) & Score::user_id.eq(user.id))
        .first_or_fail()
        .await?;
    Ok(storage::disk("local")?
        .download(&score.path)?
        .name("score.musicxml"))
}

pub mod testing {
    use super::*;

    pub fn create() -> Application {
        configure()
            .for_testing(env!("CARGO_MANIFEST_DIR"))
            .with_envs([
                ("DB_CONNECTION", "sqlite"),
                ("DATABASE_URL", "sqlite::memory:"),
                ("SESSION_DRIVER", "memory"),
                ("CACHE_STORE", "memory"),
                ("BCRYPT_ROUNDS", "4"),
            ])
            .refresh_database()
            .create()
    }
}

// Explicit local provisioning so the trial needs no registration endpoint.
#[laravel::db::seeder(default)]
pub async fn provision() -> laravel::Result<()> {
    let password = std::env::var("NOTERA_TRIAL_PASSWORD")
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| std::io::Error::other("Missing password"))
        .context("Set NOTERA_TRIAL_PASSWORD to seed the local trial account")?;
    create!(User {
        email: "musician@example.com",
        password: password,
    })
    .await?;
    Ok(())
}
