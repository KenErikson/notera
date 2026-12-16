use app::User;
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
    let file = app.get("/scores/1").with_cookies_from(&login).await;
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
        .assert_see("could not read MusicXML");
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
    app.get("/scores/2")
        .acting_as(&owner)
        .await
        .assert_download("scan.pdf");
    assert_eq!(
        app.get("/scores/3")
            .acting_as(&owner)
            .await
            .bytes()
            .as_ref(),
        include_bytes!("../fixtures/truncated.musicxml")
    );

    app.get("/scores/1").await.assert_redirect_to("/login");
    app.get("/")
        .acting_as(&other)
        .await
        .assert_ok()
        .assert_dont_see("study.musicxml");
    app.get("/scores/1")
        .acting_as(&other)
        .await
        .assert_not_found();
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
