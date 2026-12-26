// Cargo runs this file before it builds the project.
// sqlx::migrate! (src/database/pool.rs) copies the migrations into the program while it is being built. Cargo only
// rebuilds when a file it already knows changes, so without this line it misses a new migration, and the old program
// then refuses to start with VersionMissing.
fn main() {
    println!("cargo:rerun-if-changed=src/database/migrations");
}
