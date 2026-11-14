use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use clima::domain::location::{Coordinates, LocationSource, NewLocation};
use clima::infrastructure::database::locations::{LocationRepository, SqliteLocationRepository};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temporary_database_path() -> PathBuf {
    let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
    let name = format!("clima-test-{}-{serial}.db", std::process::id());
    std::env::temp_dir().join(name)
}

fn new_location(name: &str, latitude: f64, longitude: f64) -> NewLocation {
    NewLocation {
        name: name.to_string(),
        coordinates: Coordinates::new(latitude, longitude).expect("valid coordinates"),
        country: Some("España".to_string()),
        region: Some("Madrid".to_string()),
        timezone: Some("Europe/Madrid".to_string()),
        elevation: Some(665.0),
        source: LocationSource::Geocoding,
        provider: Some("open-meteo".to_string()),
        provider_id: Some(3_117_735),
        language: Some("es".to_string()),
    }
}

#[test]
fn inserts_and_reads_back_a_location() {
    let repository = SqliteLocationRepository::in_memory().expect("in-memory database");
    let stored = repository
        .insert(new_location("Madrid", 40.4165, -3.70256))
        .expect("insert");

    assert!(stored.id > 0);
    assert_eq!(stored.name, "Madrid");
    assert_eq!(stored.source, LocationSource::Geocoding);
    assert!(stored.is_favorite);

    let loaded = repository
        .find_by_id(stored.id)
        .expect("query")
        .expect("location exists");
    assert_eq!(loaded, stored);
}

#[test]
fn finds_locations_by_provider_and_coordinates() {
    let repository = SqliteLocationRepository::in_memory().expect("in-memory database");
    let stored = repository
        .insert(new_location("Madrid", 40.4165, -3.70256))
        .expect("insert");

    let by_provider = repository
        .find_by_provider_id("open-meteo", 3_117_735)
        .expect("by provider")
        .expect("found");
    assert_eq!(by_provider.id, stored.id);

    let nearby = Coordinates::new(40.41650001, -3.70256001).expect("valid coordinates");
    let by_coordinates = repository
        .find_by_coordinates(nearby)
        .expect("by coordinates")
        .expect("found");
    assert_eq!(by_coordinates.id, stored.id);

    assert!(repository
        .find_by_provider_id("open-meteo", 1)
        .expect("missing provider")
        .is_none());
    assert!(repository
        .find_by_coordinates(Coordinates::new(0.0, 0.0).expect("valid"))
        .expect("missing coordinates")
        .is_none());
}

#[test]
fn lists_locations_case_insensitively_and_deletes_them() {
    let repository = SqliteLocationRepository::in_memory().expect("in-memory database");
    let madrid = repository
        .insert(new_location("madrid", 40.4165, -3.70256))
        .expect("insert madrid");

    let mut barcelona = new_location("Barcelona", 41.3874, 2.1686);
    barcelona.provider_id = Some(3_126_768);
    let barcelona = repository.insert(barcelona).expect("insert barcelona");

    let names: Vec<String> = repository
        .list()
        .expect("list")
        .into_iter()
        .map(|location| location.name)
        .collect();
    assert_eq!(names, vec!["Barcelona", "madrid"]);

    repository.delete(madrid.id).expect("delete");
    assert!(repository.find_by_id(madrid.id).expect("query").is_none());
    assert_eq!(repository.list().expect("list").len(), 1);

    // deleting a missing row is a no-op, not an error
    repository.delete(barcelona.id).expect("delete twice");
    assert!(repository.list().expect("list").is_empty());
}

#[test]
fn persists_locations_across_reopened_connections() {
    let path = temporary_database_path();
    let stored = {
        let repository = SqliteLocationRepository::open(&path).expect("open database");
        repository
            .insert(new_location("Madrid", 40.4165, -3.70256))
            .expect("insert")
    };

    {
        let repository = SqliteLocationRepository::open(&path).expect("reopen database");
        let locations = repository.list().expect("list");
        assert_eq!(locations.len(), 1);
        assert_eq!(locations[0], stored);
    }

    let _ = std::fs::remove_file(&path);
}
