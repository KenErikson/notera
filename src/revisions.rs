use super::*;
use laravel::db;
use notera_music::Change;

#[model]
struct Revision {
    pub id: u64,
    pub score_id: u64,
    pub parent_id: u64,
    pub operation: String,
    pub snapshot: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub fn routes(route: &mut Router) {
    route.get("/scores/{piece}", resume);
    route.get("/scores/{piece}/pdf", pdf);
    route.get("/scores/{piece}/musicxml", musicxml);
    route.get("/scores/{piece}/arrangements/{version}", arrangement);
    route.get("/scores/{piece}/files/{id}", reader);
    route.post("/scores/{piece}/files/{id}/position", save_position);
    route.post("/scores/{piece}/files/{id}/revisions", revise);
    route.get("/scores/{piece}/files/{id}/revisions/{version}", export);
}

pub(super) async fn owned_score(user_id: u64, id: u64) -> laravel::Result<Score> {
    Score::query()
        .filter(Score::id.eq(id) & Score::user_id.eq(user_id))
        .first_or_fail()
        .await
}

pub(super) async fn attachment(user_id: u64, piece_id: u64, id: u64) -> laravel::Result<Score> {
    let score = owned_score(user_id, id).await?;
    if score.piece_id != piece_id {
        return Err(laravel::abort(404));
    }
    Ok(score)
}

async fn snapshot(score: &Score, version: u64) -> laravel::Result<String> {
    if score.status != "MusicXML" {
        return Err(laravel::abort(404));
    }
    if version == 0 {
        let bytes = storage::disk("local")?.get(&score.path).await?;
        return String::from_utf8(bytes.to_vec()).map_err(|_| laravel::abort(422));
    }
    let revision = Revision::query()
        .filter(Revision::score_id.eq(score.id) & Revision::id.eq(version))
        .first_or_fail()
        .await?;
    Ok(revision.snapshot)
}

#[laravel::input]
#[validate(authenticated)]
struct Position {
    revision: u64,
    page: u32,
    note: Option<u32>,
}

async fn save_position(
    user: Authenticated<User>,
    Params((piece_id, id)): Params<(u64, u64)>,
    Valid(position): Valid<Position>,
) -> laravel::Result<Response> {
    let score = attachment(user.id, piece_id, id).await?;
    if position.revision != score.active_revision {
        return Err(laravel::abort(409));
    }
    if position.page == 0 || (position.note.is_some() && score.status != "MusicXML") {
        return Err(laravel::abort(422));
    }
    db::transaction(async |tx| {
        tx.query(
            "INSERT INTO reading_positions (score_id, revision, page, note)
                  VALUES (?, ?, ?, ?) ON CONFLICT(score_id, revision)
                  DO UPDATE SET page = excluded.page, note = excluded.note",
        )
        .bind(id)
        .bind(position.revision)
        .bind(position.page)
        .bind(position.note)
        .statement()
        .await?;
        Ok(())
    })
    .await?;
    Ok(laravel::http::StatusCode::NO_CONTENT.into_response())
}

async fn resume(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<View> {
    open_preferred(user.id, id, None).await
}

async fn pdf(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<View> {
    open_preferred(user.id, id, Some("PDF")).await
}

async fn musicxml(user: Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<View> {
    open_preferred(user.id, id, Some("MusicXML")).await
}

async fn open_preferred(user_id: u64, id: u64, format: Option<&str>) -> laravel::Result<View> {
    let piece = owned_piece(user_id, id).await?;
    let files = piece_files(&piece).await?;
    let Some(file) = preferred_file(&piece, &files, format) else {
        return if format.is_none() {
            Ok(settings_view(piece, files))
        } else {
            Err(laravel::abort(404))
        };
    };
    render_reader(piece, file).await
}

async fn arrangement(
    user: Authenticated<User>,
    Params((piece_id, version)): Params<(u64, u64)>,
) -> laravel::Result<View> {
    let piece = owned_piece(user.id, piece_id).await?;
    let file_id = db::table("revisions")
        .filter(db::col("id").eq(version))
        .select(["score_id"])
        .first::<(u64,)>()
        .await?
        .ok_or_else(|| laravel::abort(404))?
        .0;
    let mut score = attachment(user.id, piece_id, file_id).await?;
    if score.active_revision != version {
        update!(score {
            active_revision: version
        })
        .await?;
    }
    render_reader(piece, &score).await
}

async fn reader(
    user: Authenticated<User>,
    Params((piece_id, id)): Params<(u64, u64)>,
) -> laravel::Result<View> {
    let score = attachment(user.id, piece_id, id).await?;
    let piece = owned_piece(user.id, score.piece_id).await?;
    render_reader(piece, &score).await
}

async fn render_reader(piece: Piece, score: &Score) -> laravel::Result<View> {
    let id = score.id;
    mark_recent(piece.user_id, piece.id, Some(id)).await?;
    let history = db::table("revisions")
        .filter(db::col("score_id").eq(score.id))
        .select(["id", "parent_id", "operation"])
        .order_by(db::col("id").desc())
        .get::<(u64, u64, String)>()
        .await?;
    let editable = if score.status == "MusicXML" {
        let xml = snapshot(score, score.active_revision).await?;
        notera_music::editable(&xml)
    } else {
        false
    };
    let (saved_page, saved_note) = db::table("reading_positions")
        .filter(db::col("score_id").eq(id) & db::col("revision").eq(score.active_revision))
        .select(["page", "note"])
        .first::<(u64, Option<u64>)>()
        .await?
        .unwrap_or((1, None));
    let recognizing = score.status == "PDF" && omr::running(&score.path);
    Ok(view(
        "reader",
        data! { score, piece, history, editable, recognizing, saved_page, saved_note },
    ))
}

async fn export(
    user: Authenticated<User>,
    Params((piece_id, id, version)): Params<(u64, u64, u64)>,
) -> laravel::Result<Response> {
    let score = attachment(user.id, piece_id, id).await?;
    let xml = snapshot(&score, version).await?;
    Ok((
        [
            ("content-type", "application/vnd.recordare.musicxml+xml"),
            (
                "content-disposition",
                &format!("attachment; filename=score-{id}-v{version}.musicxml"),
            ),
            ("cache-control", "private, no-store"),
            ("x-content-type-options", "nosniff"),
            ("content-security-policy", "default-src 'none'; sandbox"),
        ],
        xml,
    )
        .into_response())
}

#[laravel::input]
#[validate(authenticated)]
struct Edit {
    parent: u64,
    operation: String,
    interval: Option<i32>,
    note: Option<usize>,
}

async fn revise(
    user: Authenticated<User>,
    Params((piece_id, id)): Params<(u64, u64)>,
    Valid(form): Valid<Edit>,
) -> laravel::Result<Response> {
    let mut score = attachment(user.id, piece_id, id).await?;
    let source = snapshot(&score, form.parent).await?;
    let interval = form.interval.unwrap_or_default();
    let command = match form.operation.as_str() {
        "select" => None,
        "transpose" => Some((
            Change::Transpose(interval),
            format!("Transpose {interval:+} semitones"),
        )),
        "pitch" => {
            let index = form
                .note
                .filter(|&index| index < 100_000)
                .ok_or_else(|| laravel::abort(422))?;
            Some((
                Change::Pitch {
                    index,
                    semitones: interval,
                },
                format!("Note {} {interval:+} semitone", index + 1),
            ))
        }
        _ => return Err(laravel::abort(422)),
    };
    let edit = if let Some((change, operation)) = command {
        match notera_music::edit(&source, change) {
            Ok(xml) if xml.len() <= 10 * 1024 * 1024 => Some((operation, xml)),
            Ok(_) => return Err(laravel::abort(413)),
            Err(reason) => {
                return Ok(
                    (laravel::http::StatusCode::UNPROCESSABLE_ENTITY, reason).into_response()
                );
            }
        }
    } else {
        None
    };
    laravel::db::transaction(async |_| {
        let active = if let Some((operation, xml)) = edit {
            let revision = create!(Revision {
                score_id: id,
                parent_id: form.parent,
                operation: operation,
                snapshot: xml,
            })
            .await?;
            revision.id
        } else {
            form.parent
        };
        update!(score {
            active_revision: active
        })
        .await?;
        mark_recent(user.id, score.piece_id, Some(id)).await?;
        Ok(())
    })
    .await?;
    Ok(Redirect::to(format!("/scores/{piece_id}")).into_response())
}
