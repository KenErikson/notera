use app::User;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

const XML: &[u8] = include_bytes!("../../../fixtures/rehearsal.musicxml");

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
    app.get("/")
        .with_cookies_from(&login)
        .await
        .assert_ok()
        .assert_see_html("multipart/form-data");

    app.post("/scores")
        .with_cookies_from(&login)
        .attach("score", Attachment::from_data(XML, "study.txt"))
        .await
        .assert_invalid(&["score"]);
    app.post("/scores")
        .with_cookies_from(&login)
        .attach("score", Attachment::fake("oversized.musicxml", 1025))
        .await
        .assert_invalid(&["score"]);
    app.get("/")
        .with_cookies_from(&login)
        .await
        .assert_dont_see("Download score");

    app.post("/scores")
        .with_cookies_from(&login)
        .attach("score", Attachment::from_data(XML, "study.musicxml"))
        .await
        .assert_redirect_to("/")
        .assert_valid(&["score"]);
    app.get("/")
        .with_cookies_from(&login)
        .await
        .assert_see("Download score 1");
    let file = app.get("/scores/1").with_cookies_from(&login).await;
    file.assert_ok().assert_download("score.musicxml");
    assert_eq!(file.bytes().as_ref(), XML);

    app.get("/scores/1").await.assert_redirect_to("/login");
    app.get("/")
        .acting_as(&other)
        .await
        .assert_ok()
        .assert_dont_see("Download score");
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
