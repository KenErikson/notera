mod omr;
mod revisions;
use laravel::auth::{Auth, Authenticatable, RememberToken};
use laravel::axum::{Extension, extract::ConnectInfo, http::HeaderMap};
use laravel::foundation::ApplicationBuilder;
use laravel::hash::{Password, PasswordHash};
use laravel::http::UploadedFile;
use laravel::model::{self, create, model, update};
use laravel::prelude::*;
use laravel::storage::{self, FileResponse};
use laravel::time::Timestamp;
use laravel::view::View;
use sha2::{Digest, Sha256};
use std::net::SocketAddr;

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
    pub tags: String,
    pub activity: i64,
    pub last_score_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Score {
    pub piece_id: u64,
    pub active_revision: u64,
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
    route.get("/discover/{id}", discover);
    route.get("/demo", demo);
    route.post("/scores", upload_new);
    route.get("/scores/{piece}/edit", settings);
    route.post("/pieces", add_piece);
    route.post("/pieces/{id}", edit_piece);
    route.post("/pieces/{id}/delete", delete_piece);
    route.post("/scores/{piece}/files/{id}/delete", delete_file);
    route.post("/pieces/{id}/scores", upload);
    revisions::routes(route);
    route.get("/scores/{piece}/files/{id}/download", download);
    route.get("/scores/{piece}/files/{id}/recognition", recognition);
    route.post("/scores/{piece}/files/{id}/recognition", rerun_recognition);
    route.get("/scores/{piece}/files/{id}/preview", preview_pdf);
}

fn trusted_login_peer(addr: SocketAddr, headers: &HeaderMap, networks: &str, url: &str) -> bool {
    let Some(host) = headers.get("host").and_then(|h| h.to_str().ok()) else {
        return false;
    };
    !["forwarded", "x-forwarded-for", "x-real-ip"]
        .iter()
        .any(|key| headers.contains_key(*key))
        && url
            .parse::<laravel::axum::http::Uri>()
            .ok()
            .and_then(|u| u.authority().cloned())
            .is_some_and(|a| a.as_str() == host)
        && networks.split(',').any(|net| {
            net.trim()
                .parse::<ipnet::IpNet>()
                .is_ok_and(|net| net.contains(&addr.ip()))
        })
}

#[laravel::auth::page(login)]
async fn login_form(
    auth: Auth<User>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let local_peer = peer.is_some_and(|Extension(ConnectInfo(addr))| addr.ip().is_loopback());
    let local_host = headers
        .get("host")
        .and_then(|host| host.to_str().ok())
        .and_then(|host| host.parse::<laravel::axum::http::uri::Authority>().ok())
        .is_some_and(|host| matches!(host.host(), "localhost" | "127.0.0.1" | "[::1]"));

    let email = if local_peer && local_host && std::env::var("APP_ENV").as_deref() == Ok("local") {
        std::env::var("NOTERA_DEV_LOGIN_EMAIL").ok()
    } else if let Some(Extension(ConnectInfo(addr))) = peer
        && let Ok(networks) = std::env::var("NOTERA_LOGIN_NETWORKS")
        && let Ok(url) = std::env::var("APP_URL")
        && trusted_login_peer(addr, &headers, &networks, &url)
    {
        std::env::var("NOTERA_LOGIN_EMAIL").ok()
    } else {
        None
    };
    if let Some(email) = email
        && let Some(user) = User::query().filter(User::email.eq(email)).first().await?
    {
        auth.login(&user).await?;
        return Ok(Redirect::to("/").into_response());
    }

    Ok(view("login", ()).into_response())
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
    #[default]
    tag: String,
}

fn preferred_file<'a>(
    piece: &Piece,
    files: &'a [Score],
    format: Option<&str>,
) -> Option<&'a Score> {
    files
        .iter()
        .filter(|file| matches!(file.status.as_str(), "MusicXML" | "PDF"))
        .filter(|file| format.is_none_or(|name| file.status == name))
        .max_by_key(|file| {
            (
                Some(file.id) == piece.last_score_id,
                file.status == "MusicXML",
                file.id,
            )
        })
}

async fn settings(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<View> {
    let piece = owned_piece(user.id, id).await?;
    let files = piece_files(&piece).await?;
    Ok(settings_view(piece, files))
}

async fn piece_files(piece: &Piece) -> laravel::Result<Vec<Score>> {
    Score::query()
        .filter(Score::piece_id.eq(piece.id) & Score::user_id.eq(piece.user_id))
        .order_by(Score::id.desc())
        .get()
        .await
}

fn settings_view(piece: Piece, files: Vec<Score>) -> View {
    let mut primary = std::collections::BTreeMap::new();
    if let Some(file) = preferred_file(&piece, &files, None) {
        primary.insert(piece.id, file.id);
    }
    let scores = std::collections::BTreeMap::from([(piece.id, files)]);
    view(
        "library",
        data! { editing => true, pieces => vec![piece], scores, primary },
    )
}

async fn library(user: Authenticated<User>, Query(search): Query<Search>) -> laravel::Result<View> {
    let q = search.q.trim().to_lowercase();
    let mut pieces = Piece::query()
        .filter(Piece::user_id.eq(user.id))
        .order_by(Piece::title.asc())
        .get()
        .await?;
    let mut tags = std::collections::BTreeMap::new();
    for piece in &pieces {
        for tag in piece
            .tags
            .split(',')
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
        {
            tags.entry(tag.to_lowercase())
                .or_insert_with(|| tag.to_owned());
        }
    }
    let mut scores = std::collections::BTreeMap::new();
    for file in Score::query()
        .filter(Score::user_id.eq(user.id))
        .order_by(Score::id.desc())
        .get()
        .await?
    {
        scores
            .entry(file.piece_id)
            .or_insert_with(Vec::new)
            .push(file);
    }
    let tag = search.tag.to_lowercase();
    let mut primary = std::collections::BTreeMap::new();
    pieces.retain(|p| {
        if !tag.is_empty() && !p.tags.split(',').any(|t| t.trim().to_lowercase() == tag) {
            return false;
        }
        let files = scores.get(&p.id).map(Vec::as_slice).unwrap_or_default();
        let fields = [&p.title, &p.composer, &p.collection, &p.tags];
        let matches = q.split_whitespace().all(|term| {
            fields
                .iter()
                .any(|field| field.to_lowercase().contains(term))
                || files
                    .iter()
                    .any(|file| file.filename.to_lowercase().contains(term))
        });
        if matches && let Some(file) = preferred_file(p, files, None) {
            primary.insert(p.id, file.id);
        }
        matches
    });
    let mut recent: Vec<_> = pieces.iter().collect();
    recent.sort_by_key(|p| std::cmp::Reverse((p.activity, p.id)));
    recent.truncate(6);
    Ok(view(
        "library",
        data! { recent, primary, pieces, scores, tags, tag, q => search.q },
    ))
}

fn activity_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros() as i64
}

fn normalize_tags(input: &str) -> String {
    let mut seen = std::collections::HashSet::new();
    input
        .split(',')
        .map(str::trim)
        .filter(|tag| !tag.is_empty() && seen.insert(tag.to_lowercase()))
        .collect::<Vec<_>>()
        .join(", ")
}

async fn mark_recent(user_id: u64, id: u64, last_score: Option<u64>) -> laravel::Result<()> {
    let mut piece = owned_piece(user_id, id).await?;
    update!(piece {
        activity: activity_now(),
        last_score_id: last_score.or(piece.last_score_id),
    })
    .await?;
    Ok(())
}

async fn delete_piece(
    user: Authenticated<User>,
    Params(id): Params<u64>,
) -> laravel::Result<Redirect> {
    let paths = laravel::db::transaction(async |_| {
        let piece = owned_piece(user.id, id).await?;
        let files = Score::query()
            .filter(Score::piece_id.eq(id) & Score::user_id.eq(user.id))
            .get()
            .await?;
        let mut paths = Vec::new();
        for file in files {
            paths.push(file.path.clone());
            file.delete().await?;
        }
        piece.delete().await?;
        Ok(paths)
    })
    .await?;
    for path in paths {
        storage::disk("local")?.delete(&path).await?;
    }
    Ok(Redirect::to("/"))
}

async fn delete_file(
    user: Authenticated<User>,
    Params((piece_id, id)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    let path = laravel::db::transaction(async |_| {
        let file = revisions::attachment(user.id, piece_id, id).await?;
        let path = file.path.clone();
        file.delete().await?;
        mark_recent(user.id, piece_id, None).await?;
        Ok(path)
    })
    .await?;
    storage::disk("local")?.delete(&path).await?;
    Ok(Redirect::to("/"))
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
    #[validate(max_length(500))]
    tags: Option<String>,
}

async fn add_piece(
    user: Authenticated<User>,
    Valid(form): Valid<Metadata>,
) -> laravel::Result<Redirect> {
    let piece = create!(Piece {
        user_id: user.id,
        title: form.title,
        activity: activity_now(),
        last_score_id: None::<u64>,
        tags: normalize_tags(form.tags.as_deref().unwrap_or_default()),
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
        activity: activity_now(),
        tags: normalize_tags(form.tags.as_deref().unwrap_or_default()),
        composer: form.composer.unwrap_or_else(|| piece.composer.clone()),
        collection: form.collection.unwrap_or_else(|| piece.collection.clone()),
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
    if std::str::from_utf8(bytes).is_ok_and(notera_music::recognized) {
        "MusicXML"
    } else {
        "Stored, but could not read MusicXML"
    }
}

#[laravel::input]
#[validate(authenticated)]
struct Upload {
    #[validate(required, extensions("musicxml", "pdf"), max_kilobytes(10240))]
    score: UploadedFile,
    #[validate(max_length(200))]
    title: Option<String>,
    #[validate(max_length(500))]
    tags: Option<String>,
}

async fn upload_new(
    user: Authenticated<User>,
    headers: HeaderMap,
    Valid(form): Valid<Upload>,
) -> laravel::Result<Redirect> {
    save_score(user.id, None, form, headers.contains_key("x-batch-upload")).await
}

async fn upload(
    user: Authenticated<User>,
    Params(id): Params<u64>,
    headers: HeaderMap,
    Valid(form): Valid<Upload>,
) -> laravel::Result<Redirect> {
    owned_piece(user.id, id).await?;
    save_score(
        user.id,
        Some(id),
        form,
        headers.contains_key("x-batch-upload"),
    )
    .await
}

async fn save_score(
    user_id: u64,
    piece_id: Option<u64>,
    form: Upload,
    batch: bool,
) -> laravel::Result<Redirect> {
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
    let saved = laravel::db::transaction(async |_| {
        let id = match piece_id {
            Some(id) => {
                owned_piece(user_id, id).await?;
                id
            }
            None => {
                let stem = filename
                    .rsplit_once('.')
                    .map_or(filename.as_str(), |(stem, _)| stem);
                let title = form.title.as_deref().unwrap_or_default().trim();
                let title = if title.is_empty() { stem.trim() } else { title };
                let title = if title.is_empty() { "Untitled" } else { title };
                let piece = create!(Piece {
                    user_id: user_id,
                    title: title.chars().take(200).collect::<String>(),
                    activity: activity_now(),
                    last_score_id: None::<u64>,
                    tags: normalize_tags(form.tags.as_deref().unwrap_or_default()),
                    composer: "",
                    collection: "",
                })
                .await?;
                piece.id
            }
        };
        let file = create!(Score {
            user_id: user_id,
            piece_id: id,
            active_revision: 0_u64,
            filename: filename.clone(),
            checksum: checksum,
            status: status,
            path: path.clone()
        })
        .await?;
        mark_recent(user_id, id, Some(file.id)).await?;
        Ok((id, file.id))
    })
    .await;
    match saved {
        Ok((id, score_id)) if status == "PDF" => {
            omr::start(user_id, score_id, path, filename);
            if batch {
                return Ok(Redirect::to("/"));
            }
            Ok(Redirect::to(format!("/scores/{id}?recognizing=1")))
        }
        Ok((id, _)) if piece_id.is_none() => Ok(Redirect::to(format!("/#piece-{id}"))),
        Ok(_) => Ok(Redirect::to("/")),
        Err(error) => {
            storage::disk("local")?.delete(&path).await?;
            Err(error)
        }
    }
}

async fn owned_pdf(user_id: u64, piece_id: u64, id: u64) -> laravel::Result<Score> {
    let score = revisions::attachment(user_id, piece_id, id).await?;
    if score.status != "PDF" {
        return Err(laravel::abort(404));
    }
    Ok(score)
}

async fn rerun_recognition(
    user: Authenticated<User>,
    Params((piece_id, id)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    let score = owned_pdf(user.id, piece_id, id).await?;
    let run = omr::start(user.id, id, score.path, score.filename);
    Ok(Redirect::to(format!(
        "/scores/{piece_id}/files/{id}?recognizing=1&run={run}"
    )))
}

#[laravel::query]
struct RecognitionQuery {
    #[default]
    run: String,
}

async fn recognition(
    user: Authenticated<User>,
    Params((piece_id, id)): Params<(u64, u64)>,
    Query(query): Query<RecognitionQuery>,
) -> laravel::Result<Response> {
    let score = owned_pdf(user.id, piece_id, id).await?;
    let state = if omr::running(&score.path) {
        "pending".to_string()
    } else {
        // A failed retry must not be reported as a successful earlier scan.
        // Before reruns were supported, exports had no run ID.
        let prefix = format!("{}.", score.path);
        let target = format!("{}{}.musicxml", prefix, query.run);
        Score::query()
            .filter(
                Score::user_id.eq(user.id)
                    & Score::piece_id.eq(piece_id)
                    & Score::status.eq("MusicXML"),
            )
            .order_by(Score::id.desc())
            .get()
            .await?
            .into_iter()
            .find(|file| {
                if query.run.is_empty() {
                    file.path.starts_with(&prefix) && file.path.ends_with(".musicxml")
                } else {
                    file.path == target
                }
            })
            .map_or_else(|| "unavailable".to_string(), |xml| xml.id.to_string())
    };
    Ok(([("cache-control", "private, no-store")], state).into_response())
}

async fn demo(_user: Authenticated<User>) -> View {
    view("reader", data! { catalog_id => "demo" })
}

async fn discover(_user: Authenticated<User>, Params(id): Params<u64>) -> View {
    view("reader", data! { catalog_id => id })
}

async fn preview_pdf(
    user: Authenticated<User>,
    Params((piece_id, id)): Params<(u64, u64)>,
) -> laravel::Result<Response> {
    let score = owned_pdf(user.id, piece_id, id).await?;
    let bytes = storage::disk("local")?.get(&score.path).await?;
    mark_recent(user.id, score.piece_id, Some(score.id)).await?;
    Ok((
        [
            ("content-type", "application/pdf"),
            ("content-disposition", "inline"),
            ("cache-control", "private, no-store"),
            ("x-content-type-options", "nosniff"),
            (
                "content-security-policy",
                "default-src 'none'; frame-ancestors 'none'",
            ),
        ],
        bytes,
    )
        .into_response())
}

async fn download(
    user: Authenticated<User>,
    Params((piece_id, id)): Params<(u64, u64)>,
) -> laravel::Result<FileResponse> {
    let score = revisions::attachment(user.id, piece_id, id).await?;
    mark_recent(user.id, score.piece_id, None).await?;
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

#[cfg(test)]
mod login_tests {
    use super::*;
    #[test]
    fn restrict_automatic_login_to_direct_trusted_connections() {
        let mut headers = HeaderMap::new();
        headers.insert("host", "example.test:8000".parse().unwrap());
        let allowed = |ip: &str, h: &HeaderMap| {
            trusted_login_peer(
                ip.parse().unwrap(),
                h,
                "192.168.0.0/16,10.0.0.0/8",
                "http://example.test:8000",
            )
        };
        assert!(allowed("192.168.10.110:1234", &headers));
        assert!(allowed("10.255.1.1:1234", &headers));
        assert!(!allowed("192.169.0.1:1234", &headers));
        assert!(!allowed("11.0.0.1:1234", &headers));
        assert!(!allowed("10.0.0.1:1234", &HeaderMap::new()));
        headers.insert("x-forwarded-for", "10.1.2.3".parse().unwrap());
        assert!(!allowed("10.0.0.1:1234", &headers));
    }
}
