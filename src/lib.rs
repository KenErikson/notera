use laravel::auth::{Auth, Authenticatable, RememberToken};
use laravel::foundation::ApplicationBuilder;
use laravel::hash::{Password, PasswordHash};
use laravel::http::UploadedFile;
use laravel::model::{self, create, model, update};
use laravel::prelude::*;
use laravel::storage::{self, FileResponse};
use laravel::time::Timestamp;
use laravel::view::View;
use sha2::{Digest, Sha256};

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
pub struct Piece {
    pub id: u64,
    pub user_id: u64,
    pub title: String,
    pub composer: String,
    pub collection: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Score {
    pub piece_id: u64,
    pub filename: String,
    pub checksum: String,
    pub status: String,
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
    route.post("/pieces", add_piece);
    route.post("/pieces/{id}", edit_piece);
    route.post("/pieces/{id}/scores", upload);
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

#[laravel::query]
struct Search {
    #[default]
    q: String,
}

async fn library(user: Authenticated<User>, Query(search): Query<Search>) -> laravel::Result<View> {
    let q = search.q.trim().to_lowercase();
    let mut pieces = Piece::query()
        .filter(Piece::user_id.eq(user.id))
        .order_by(Piece::title.asc())
        .get()
        .await?;
    pieces.retain(|p| {
        [&p.title, &p.composer, &p.collection]
            .iter()
            .any(|field| field.to_lowercase().contains(&q))
    });
    let scores = Score::query()
        .filter(Score::user_id.eq(user.id))
        .get()
        .await?;
    Ok(view("library", data! { pieces, scores, q => search.q }))
}

#[laravel::input]
#[validate(authenticated)]
struct Metadata {
    #[validate(required, max_length(200))]
    title: String,
    #[validate(max_length(200))]
    composer: Option<String>,
    #[validate(max_length(200))]
    collection: Option<String>,
}

async fn add_piece(
    user: Authenticated<User>,
    Valid(form): Valid<Metadata>,
) -> laravel::Result<Redirect> {
    let piece = create!(Piece {
        user_id: user.id,
        title: form.title,
        composer: form.composer.unwrap_or_default(),
        collection: form.collection.unwrap_or_default(),
    })
    .await?;
    Ok(Redirect::to(format!("/#piece-{}", piece.id)))
}

async fn owned_piece(user_id: u64, id: u64) -> laravel::Result<Piece> {
    Piece::query()
        .filter(Piece::id.eq(id) & Piece::user_id.eq(user_id))
        .first_or_fail()
        .await
}

async fn edit_piece(
    user: Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Metadata>,
) -> laravel::Result<Redirect> {
    let mut piece = owned_piece(user.id, id).await?;
    update!(piece {
        title: form.title,
        composer: form.composer.unwrap_or_default(),
        collection: form.collection.unwrap_or_default(),
    })
    .await?;
    Ok(Redirect::to(format!("/#piece-{id}")))
}

fn inspect(filename: &str, bytes: &[u8]) -> &'static str {
    if filename.to_ascii_lowercase().ends_with(".pdf") {
        return if bytes.starts_with(b"%PDF-") {
            "PDF"
        } else {
            "Unrecognized PDF header"
        };
    }
    let options = roxmltree::ParsingOptions {
        nodes_limit: 100_000,
        allow_dtd: false,
        ..Default::default()
    };
    match std::str::from_utf8(bytes)
        .ok()
        .and_then(|xml| roxmltree::Document::parse_with_options(xml, options).ok())
    {
        Some(doc)
            if matches!(
                doc.root_element().tag_name().name(),
                "score-partwise" | "score-timewise"
            ) =>
        {
            "MusicXML"
        }
        _ => "Stored, but could not read MusicXML",
    }
}

#[laravel::input]
#[validate(authenticated)]
struct Upload {
    #[validate(required, extensions("musicxml", "pdf"), max_kilobytes(10240))]
    score: UploadedFile,
}

async fn upload(
    user: Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Upload>,
) -> laravel::Result<Redirect> {
    owned_piece(user.id, id).await?;
    let filename = form
        .score
        .client_name()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_string();
    let bytes = form.score.bytes().await?;
    let checksum = hex::encode(Sha256::digest(&bytes));
    let status = inspect(&filename, &bytes);
    let path = form.score.store("scores").disk("local").await?;
    if let Err(error) = create!(Score {
        user_id: user.id,
        piece_id: id,
        filename: filename,
        checksum: checksum,
        status: status,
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
        .content_type("application/octet-stream")
        .name(score.filename))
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

// Provision accounts from the operator CLI only.
#[laravel::db::seeder(default)]
pub async fn provision() -> laravel::Result<()> {
    let password = std::env::var("NOTERA_PASSWORD")
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| std::io::Error::other("Missing password"))
        .context("Set NOTERA_PASSWORD to provision an account")?;
    create!(User {
        email: std::env::var("NOTERA_EMAIL").context("Set NOTERA_EMAIL")?,
        password: password,
    })
    .await?;
    Ok(())
}
