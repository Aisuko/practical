#![cfg(all(feature = "acps", feature = "ca2kg", feature = "fairtot"))]

use practical::{acps, ca2kg, core, fairtot};

#[test]
fn modules_are_reachable() {
    let client = core::Client::new("http://localhost", "key", "model");
    let _ = acps::Acps::new(client.clone(), Vec::new());
    let _ = ca2kg::Ca2kg::new(client.clone());
    let _ = fairtot::FairTot::new(client);
}
