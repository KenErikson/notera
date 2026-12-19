use app::{Score, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

const XML: &[u8] = include_bytes!("../fixtures/rehearsal.musicxml");

#[laravel::test]
async fn private_round_trip(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let owner = create!(User {
        email: "owner@example.com",
        password: "study-password",
    })
    .await?;
    let other = create!(User {
        email: "other@example.com",
        password: "different-password",
    })
    .await?;

    app.get("/").await.assert_redirect_to("/login");
    app.get("/login")
        .await
        .assert_ok()
        .assert_see_html("name=\"_token\"");
    app.post("/login")
        .form([("email", "owner@example.com"), ("password", "incorrect")])
        .await
        .assert_guest();

    let login = app
        .post("/login")
        .form([
            ("email", "owner@example.com"),
            ("password", "study-password"),
        ])
        .await;
    login
        .assert_redirect_to("/")
        .assert_authenticated_as(&owner);
    app.post("/pieces")
        .with_cookies_from(&login)
        .form([
            ("title", "Study"),
            ("composer", "A. Musician"),
            ("collection", "December"),
        ])
        .await
        .assert_redirect()
        .assert_valid(&["title"]);
    app.get("/")
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_see_html("multipart/form-data");

    app.post("/pieces/1/scores")
        .with_cookies_from(&login)
        .attach("score", Attachment::from_data(XML, "study.txt"))
        .await
        .assert_invalid(&["score"]);
    app.post("/pieces/1/scores")
        .with_cookies_from(&login)
        .attach("score", Attachment::fake("oversized.musicxml", 10241))
        .await
        .assert_invalid(&["score"]);
    app.get("/")
        .with_cookies_from(&login)
        .await
        .assert_dont_see("study.musicxml");

    app.post("/pieces/1/scores")
        .with_cookies_from(&login)
        .attach("score", Attachment::from_data(XML, "study.musicxml"))
        .await
        .assert_redirect_to("/")
        .assert_valid(&["score"]);
    app.get("/")
        .with_cookies_from(&login)
        .await
        .assert_see("study.musicxml");
    let file = app
        .get("/scores/1/files/1/download")
        .with_cookies_from(&login)
        .await;
    file.assert_ok().assert_download("study.musicxml");
    assert_eq!(file.bytes().as_ref(), XML);

    for (name, bytes) in [
        (
            "scan.pdf",
            include_bytes!("../fixtures/rehearsal.pdf").as_slice(),
        ),
        (
            "broken.musicxml",
            include_bytes!("../fixtures/truncated.musicxml").as_slice(),
        ),
    ] {
        app.post("/pieces/1/scores")
            .acting_as(&owner)
            .attach("score", Attachment::from_data(bytes, name))
            .await
            .assert_valid(&["score"]);
    }
    app.get("/")
        .acting_as(&owner)
        .await
        .assert_see("scan.pdf")
        .assert_see_html(r#"href="/scores/1/pdf">Open PDF</a>"#)
        .assert_see_html(r#"href="/scores/1/musicxml">Open MusicXML</a>"#)
        .assert_see("/scores/1/files/2/preview")
        .assert_see("could not read MusicXML");
    app.get("/scores/1/files/2")
        .acting_as(&owner)
        .await
        .assert_see_html(r#"data-source="/scores/1/files/2/download""#);
    for (route, file) in [("musicxml", 1), ("pdf", 2)] {
        app.get(&format!("/scores/1/{route}"))
            .acting_as(&owner)
            .await
            .assert_see_html(&format!(r#"data-source="/scores/1/files/{file}/download""#));
        app.get("/scores/1")
            .acting_as(&owner)
            .await
            .assert_see_html(&format!(r#"data-source="/scores/1/files/{file}/download""#));
    }
    app.get("/scores/1/files/1/download")
        .acting_as(&owner)
        .await
        .assert_ok();
    app.get("/scores/1")
        .acting_as(&owner)
        .await
        .assert_see_html(r#"data-source="/scores/1/files/2/download""#);
    app.get("/scores/1/edit")
        .acting_as(&owner)
        .await
        .assert_see_html("<details open>");
    let preview = app.get("/scores/1/files/2/preview").acting_as(&owner).await;
    preview
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header("content-disposition", "inline")
        .assert_header("cache-control", "private, no-store");
    assert_eq!(
        preview.bytes().as_ref(),
        include_bytes!("../fixtures/rehearsal.pdf")
    );
    for (path, user) in [
        ("/scores/1/files/2/recognition", &other),
        ("/scores/1/files/1/recognition", &owner),
        ("/scores/2/files/2/recognition", &owner),
    ] {
        app.post(path).acting_as(user).await.assert_not_found();
    }
    app.get("/scores/1/files/2/preview")
        .acting_as(&other)
        .await
        .assert_not_found();
    app.get("/scores/1/files/1/preview")
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.get("/scores/1/files/2/preview")
        .await
        .assert_redirect_to("/login");
    app.post("/pieces/1")
        .acting_as(&other)
        .form([("title", "Stolen")])
        .await
        .assert_not_found();
    app.post("/pieces/1/scores")
        .acting_as(&other)
        .attach("score", Attachment::from_data(XML, "part.musicxml"))
        .await
        .assert_not_found();
    app.get("/?q=december")
        .acting_as(&owner)
        .await
        .assert_see("Study");
    app.post("/pieces/1")
        .acting_as(&owner)
        .form([
            ("title", "Nocturne"),
            ("composer", "Jones"),
            ("collection", "Winter"),
        ])
        .await
        .assert_redirect();
    app.get("/?q=december")
        .acting_as(&owner)
        .await
        .assert_dont_see("study.musicxml");
    app.get("/?q=jones")
        .acting_as(&owner)
        .await
        .assert_see("Nocturne")
        .assert_see("scan.pdf");
    app.get("/scores/1/files/2/download")
        .acting_as(&owner)
        .await
        .assert_download("scan.pdf");
    let broken = Score::query()
        .filter(Score::filename.eq("broken.musicxml"))
        .first_or_fail()
        .await?;
    assert_eq!(
        app.get(&format!("/scores/1/files/{}/download", broken.id))
            .acting_as(&owner)
            .await
            .bytes()
            .as_ref(),
        include_bytes!("../fixtures/truncated.musicxml")
    );

    app.get("/scores/1/files/1/download")
        .await
        .assert_redirect_to("/login");
    app.get("/")
        .acting_as(&other)
        .await
        .assert_ok()
        .assert_dont_see("study.musicxml");
    app.get("/scores/1/files/1/download")
        .acting_as(&other)
        .await
        .assert_not_found();
    app.post("/pieces/1/scores")
        .acting_as(&owner)
        .attach(
            "score",
            Attachment::from_data(
                include_bytes!("../fixtures/rehearsal.pdf").as_slice(),
                "second.pdf",
            ),
        )
        .await
        .assert_redirect();
    app.get("/scores/1/edit")
        .acting_as(&owner)
        .await
        .assert_see_html(r#"href="/scores/1/files/2">Open PDF</a>"#)
        .assert_see_html(r#"href="/scores/1/files/4">Open PDF</a>"#)
        .assert_see_html(r#"href="/scores/1/musicxml">Open MusicXML</a>"#);
    app.post("/pieces/1/scores")
        .acting_as(&owner)
        .attach("score", Attachment::from_data(XML, "second.musicxml"))
        .await
        .assert_redirect();
    app.get("/")
        .acting_as(&owner)
        .await
        .assert_see_html(r#"href="/scores/1/files/1">Open MusicXML</a>"#)
        .assert_see_html(r#"href="/scores/1/files/5">Open MusicXML</a>"#);
    app.post("/logout")
        .with_cookies_from(&login)
        .await
        .assert_guest();
    Ok(())
}

#[laravel::test]
async fn metadata_is_escaped_and_anonymous_writes_fail(app: Application) -> laravel::Result<()> {
    let owner = create!(User {
        email: "private@example.com",
        password: "example-password",
    })
    .await?;
    let title = "Sonata <study>";
    app.post("/pieces")
        .form([("title", title)])
        .await
        .assert_redirect_to("/login");
    app.get("/")
        .acting_as(&owner)
        .await
        .assert_dont_see("Sonata");
    app.post("/pieces")
        .acting_as(&owner)
        .form([("title", title)])
        .await
        .assert_redirect();
    app.get("/?q=SONATA")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_see_html("Sonata &lt;study&gt;")
        .assert_dont_see_html("Sonata <study>");
    Ok(())
}

#[laravel::test]
async fn upload_creates_a_titled_piece(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let owner = create!(User {
        email: "upload@example.com",
        password: "example-password",
    })
    .await?;
    app.post("/scores")
        .acting_as(&owner)
        .attach(
            "score",
            Attachment::from_data(
                include_bytes!("../fixtures/rehearsal.pdf").as_slice(),
                "Study No. 2.pdf",
            ),
        )
        .await
        .assert_redirect_to("/scores/1?recognizing=1");
    app.post("/scores")
        .acting_as(&owner)
        .attach("score", Attachment::from_data(XML, "Rehearsal.musicxml"))
        .await
        .assert_redirect_to("/#piece-2");
    app.get("/")
        .acting_as(&owner)
        .await
        .assert_see_html("<h2>Study No. 2</h2>")
        .assert_see_html("href=\"/scores/1\"")
        .assert_see("Open score")
        .assert_see_html("<h2>Rehearsal</h2>")
        .assert_see("/scores/1/files/1/preview");
    let other = create!(User {
        email: "someone@example.com",
        password: "example-password",
    })
    .await?;
    for path in ["/pieces/1/delete", "/scores/1/files/1/delete"] {
        app.post(path).acting_as(&other).await.assert_not_found();
    }
    app.post("/pieces/1")
        .acting_as(&owner)
        .form([("title", "Study"), ("tags", "Jazz, jazz, Piano")])
        .await
        .assert_redirect();
    app.get("/?tag=jazz")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_see_html("<small>Jazz, Piano</small>")
        .assert_dont_see("Rehearsal.musicxml");
    app.post("/pieces/1")
        .acting_as(&owner)
        .form([("title", "Study"), ("tags", "")])
        .await
        .assert_redirect();
    app.get("/").acting_as(&owner).await.assert_dont_see("Jazz");
    let rehearsal = Score::query()
        .filter(Score::piece_id.eq(2_u64))
        .first_or_fail()
        .await?;
    for url in [
        format!("/scores/1/files/{}", rehearsal.id),
        format!("/scores/1/files/{}/download", rehearsal.id),
    ] {
        app.get(&url).acting_as(&owner).await.assert_not_found();
    }
    let path = format!("/scores/2/files/{}", rehearsal.id);
    app.get(&path).acting_as(&owner).await.assert_ok();
    let library = app.get("/").acting_as(&owner).await;
    let html = std::str::from_utf8(library.bytes().as_ref()).unwrap();
    assert!(html.find("#piece-2").unwrap() < html.find("#piece-1").unwrap());
    app.post(&format!("{path}/delete"))
        .acting_as(&owner)
        .await
        .assert_redirect();
    app.get(&path).acting_as(&owner).await.assert_not_found();
    app.post("/pieces/1/delete")
        .acting_as(&owner)
        .await
        .assert_redirect();
    app.get("/scores/1/files/1/download")
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.get("/")
        .acting_as(&owner)
        .await
        .assert_dont_see("Study")
        .assert_see("Rehearsal");
    Ok(())
}

#[laravel::test]
async fn arrangements_are_private_and_can_branch(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let owner = create!(User {
        email: "melody@example.com",
        password: "example-password"
    })
    .await?;
    let other = create!(User {
        email: "visitor@example.com",
        password: "example-password"
    })
    .await?;
    for user in [&owner, &other] {
        app.post("/scores")
            .acting_as(user)
            .attach("score", Attachment::from_data(XML, "study.musicxml"))
            .await
            .assert_redirect();
    }
    let bookmark = [("revision", "0"), ("page", "2"), ("note", "9")];
    app.post("/scores/1/files/1/position")
        .acting_as(&other)
        .form(bookmark)
        .await
        .assert_not_found();
    app.post("/scores/1/files/1/position")
        .acting_as(&owner)
        .form(bookmark)
        .await
        .assert_status(204);
    app.get("/scores/1/files/1")
        .acting_as(&owner)
        .await
        .assert_see_html(r#"data-page="2" data-note="9""#);
    let endpoint = "/scores/1/files/1/revisions";
    let up = [
        ("parent", "0"),
        ("operation", "transpose"),
        ("interval", "2"),
    ];
    app.post(endpoint)
        .acting_as(&other)
        .form(up)
        .await
        .assert_not_found();
    app.post(endpoint)
        .acting_as(&owner)
        .form(up)
        .await
        .assert_redirect();
    app.post("/scores/1/files/1/position")
        .acting_as(&owner)
        .form(bookmark)
        .await
        .assert_status(409);
    app.get("/scores/1/files/1")
        .acting_as(&owner)
        .await
        .assert_see_html(r#"data-page="1" data-note="""#);
    app.get("/scores/1/files/1")
        .acting_as(&other)
        .await
        .assert_not_found();
    app.get("/scores/1/files/1/revisions/1")
        .acting_as(&other)
        .await
        .assert_not_found();
    app.get("/scores/2/files/2/revisions/1")
        .acting_as(&other)
        .await
        .assert_not_found();
    app.post("/scores/2/files/2/revisions")
        .acting_as(&other)
        .form([("parent", "1"), ("operation", "select")])
        .await
        .assert_not_found();
    app.post(endpoint)
        .acting_as(&owner)
        .form([("parent", "0"), ("operation", "select")])
        .await
        .assert_redirect();
    app.post(endpoint)
        .acting_as(&owner)
        .form([
            ("parent", "0"),
            ("operation", "pitch"),
            ("note", "0"),
            ("interval", "1"),
        ])
        .await
        .assert_redirect();
    app.get("/scores/1/files/1")
        .acting_as(&owner)
        .await
        .assert_see("v1 · Transpose")
        .assert_see("v2 · Note");
    app.get("/scores/1/files/1/revisions/1")
        .acting_as(&owner)
        .await
        .assert_see_html("<fifths>2</fifths>");
    app.get("/scores/1/files/1/revisions/2")
        .acting_as(&owner)
        .await
        .assert_see_html("<step>C</step><alter>1</alter>");
    app.post(endpoint)
        .acting_as(&owner)
        .form([
            ("parent", "2"),
            ("operation", "pitch"),
            ("note", "4"),
            ("interval", "1"),
        ])
        .await
        .assert_status(422);
    app.get("/scores/1/files/1")
        .acting_as(&owner)
        .await
        .assert_see_html("data-source=\"/scores/1/files/1/revisions/2\"");
    assert_eq!(
        app.get("/scores/1/files/1/download")
            .acting_as(&owner)
            .await
            .bytes()
            .as_ref(),
        XML
    );
    for url in [
        "/scores/1",
        "/scores/1/edit",
        "/scores/1/arrangements/1",
        "/scores/2/arrangements/1",
    ] {
        app.get(url).acting_as(&other).await.assert_not_found();
    }
    for url in ["/scores/1/arrangements/1", "/scores/1"] {
        app.get(url)
            .acting_as(&owner)
            .await
            .assert_see_html(r#"data-source="/scores/1/files/1/revisions/1""#);
    }
    app.get("/scores/1/pdf")
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.post("/scores/1/files/1/delete")
        .acting_as(&owner)
        .await
        .assert_redirect();
    app.get("/scores/1")
        .acting_as(&owner)
        .await
        .assert_see_html("<details open>");
    assert_eq!(laravel::db::table("revisions").count().await?, 0);
    Ok(())
}
