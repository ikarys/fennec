//! The folders a request can work in: made from the page, and on a disk of Windows.

use std::fs;

use serde_json::{Value, json};

use super::place::Place;
use crate::review::git::tests::{git, repository};

#[test]
fn a_folder_is_made_from_the_page_and_nothing_is_overwritten() {
    let place = Place::new();
    let make = |body: Value| place.post("/api/folders", &body);
    let made = make(json!({ "inside": "~/project", "name": "shop" }));
    assert_eq!(made.status, 201, "{made:?}");
    assert_eq!(made.body["path"], "~/project/shop");
    assert_eq!(made.body["trail"][1]["name"], "shop");
    assert!(place.project().join("shop").is_dir());
    let again = make(json!({ "inside": "~/project", "name": "shop" }));
    assert_eq!(
        (again.status, &again.body["error"]),
        (409, &json!("shop is already there"))
    );
    let hostile = json!({ "inside": "/tmp", "name": "fennec-never" });
    assert_eq!(make(hostile).status, 400);
    assert_eq!(make(json!({ "name": "shop" })).status, 422);
}

#[test]
fn a_repository_on_a_disk_of_windows_is_a_project_like_another() {
    let place = Place::new();
    let disk = place.project().join("../../c");
    fs::create_dir_all(disk.join("work/shop/web")).unwrap();
    let disk = disk.canonicalize().unwrap();
    let shop = disk.join("work/shop");
    fs::write(shop.join("a.txt"), "one\n").unwrap();
    fs::write(shop.join("web/b.txt"), "one\n").unwrap();
    repository(&shop);

    let listed = place.get(&format!("/api/folders?path={}", disk.display()));
    let drive = json!({ "name": "C:", "path": disk, "here": true });
    assert_eq!(listed.body["places"][1], drive);
    let whole = place.post("/api/conversations", &json!({ "source": disk }));
    assert_eq!(whole.status, 400);

    let id = place.conversation(&shop.display().to_string());
    place.does(|work, _| {
        assert!(work.join("web/b.txt").exists());
        fs::write(work.join("a.txt"), "two\n").unwrap();
        Ok("ok".into())
    });
    let c = place.talk(&id, "change it");
    assert_eq!(
        c["approval"]["place"],
        json!({ "folder": shop, "git": { "branch": "main", "refusal": "" } })
    );
    let commit = json!({ "commit": { "message": "feat: change", "branch": "main" } });
    let accepted = place.post(&format!("/api/conversations/{id}/accept"), &commit);
    assert_eq!(accepted.status, 200, "{accepted:?}");
    assert_eq!(fs::read_to_string(shop.join("a.txt")).unwrap(), "two\n");
    assert_eq!(git(&shop, &["status", "--porcelain"]), "");

    // What is kept for a folder of the repository is kept for all of it.
    let web = place.conversation(&shop.join("web").display().to_string());
    place.act(&web, "messages", &json!({ "text": "/remember Use tabs" }));
    let kept = place.get("/api/settings/memory").body;
    assert_eq!(kept["sheets"][0]["label"], json!(shop), "{kept}");
}
