use axum::{Router, routing::get, serve};
use rand::{distributions::Alphanumeric, Rng};


async fn init_sqlite_db() -> Result<sqlx::SqlitePool, sqlx::Error> {
    // Hardcoded database URL
    let db_url = "sqlite:pastebin.db";
    // Create a connection pool
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(5)
        .connect(db_url)
        .await?;

    // Create the pastebin table if it doesn't exist
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS pastebin (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            hash TEXT UNIQUE NOT NULL,
            title TEXT,
            content TEXT NOT NULL,
            password TEXT
        )
        "#
    )
    .execute(&pool);
    use axum::{
        extract::{Path, State},
        http::{HeaderMap, StatusCode},
        response::Json,
        routing::{delete, get, post},
        Router,
    };
    use serde::{Deserialize, Serialize};
    use sqlx::SqlitePool;
    use uuid::Uuid;
    use chrono::{DateTime, Utc};
    
    // Request/Response types
    
    #[derive(Debug, Deserialize)]
    pub struct CreatePasteRequest {
        pub title: Option<String>,
        pub content: String,
        pub expires_after_mins: Option<i64>,
        pub management_password: Option<String>,
    }
    
    #[derive(Debug, Serialize)]
    pub struct PasteCreatedResponse {
        pub id: String,
    }
    
    #[derive(Debug, Serialize)]
    pub struct PasteContent {
        pub id: String,
        pub title: Option<String>,
        pub content: String,
        pub created_at: String,
    }
    
    // Database model
    
    #[derive(Debug, sqlx::FromRow)]
    struct PasteRow {
        id: String,
        title: Option<String>,
        content: String,
        created_at: String,
        expires_at: Option<String>,
        management_password: Option<String>,
        read_password: Option<String>,
    }
    
    // API State
    
    #[derive(Clone)]
    pub struct AppState {
        pub pool: SqlitePool,
    }
    
    // Database initialization
    
    /// Initialize the database with the correct schema for the pastebin API
    pub async fn init_database(pool: &SqlitePool) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS pastebin (
                id TEXT PRIMARY KEY,
                title TEXT,
                content TEXT NOT NULL,
                created_at TEXT NOT NULL,
                expires_at TEXT,
                management_password TEXT,
                read_password TEXT
            )
            "#
        )
        .execute(pool)
        .await?;
    
        Ok(())
    }
    
    // Routes
    
    pub fn router() -> Router<AppState> {
        Router::new()
            .route("/pastes", post(create_paste))
            .route("/pastes/:id", get(get_paste))
            .route("/pastes/:id", delete(delete_paste))
    }
    
    // Handlers
    
    /// POST /pastes - Create a new paste
    pub async fn create_paste(
        State(state): State<AppState>,
        Json(request): Json<CreatePasteRequest>,
    ) -> Result<Json<PasteCreatedResponse>, StatusCode> {
        // Validate required fields
        if request.content.trim().is_empty() {
            return Err(StatusCode::BAD_REQUEST);
        }
    
        // Generate UUID for the paste
        let id = Uuid::new_v4().to_string();
        let now = Utc::now();
    
        // Calculate expiration time if provided
        let expires_at = request.expires_after_mins.map(|mins| {
            now + chrono::Duration::minutes(mins)
        });
    
        // Insert into database
        let result = sqlx::query(
            r#"
            INSERT INTO pastebin (
                id, title, content, created_at, expires_at, 
                management_password, read_password
            ) VALUES (?, ?, ?, ?, ?, ?, ?)
            "#
        )
        .bind(&id)
        .bind(request.title.as_deref())
        .bind(&request.content)
        .bind(now.to_rfc3339())
        .bind(expires_at.map(|dt| dt.to_rfc3339()))
        .bind(request.management_password.as_deref())
        .bind(None::<String>) // read_password can be added later if needed
        .execute(&state.pool)
        .await;
    
        match result {
            Ok(_) => Ok(Json(PasteCreatedResponse { id })),
            Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
        }
    }
    
    /// GET /pastes/{id} - Retrieve a paste by ID
    pub async fn get_paste(
        State(state): State<AppState>,
        Path(id): Path<String>,
        headers: HeaderMap,
    ) -> Result<Json<PasteContent>, StatusCode> {
        // Get optional read password from header
        let read_password = headers
            .get("X-Paste-Read-Password")
            .and_then(|h| h.to_str().ok())
            .map(|s| s.to_string());
    
        // Fetch paste from database
        let paste_result = sqlx::query_as::<_, PasteRow>(
            r#"
            SELECT id, title, content, created_at, expires_at, 
                   management_password, read_password
            FROM pastebin
            WHERE id = ?
            "#
        )
        .bind(&id)
        .fetch_optional(&state.pool)
        .await;
    
        let paste = match paste_result {
            Ok(Some(p)) => p,
            Ok(None) => return Err(StatusCode::NOT_FOUND),
            Err(_) => return Err(StatusCode::INTERNAL_SERVER_ERROR),
        };
    
        // Check if paste has expired
        if let Some(expires_at_str) = &paste.expires_at {
            if let Ok(expires_at) = DateTime::parse_from_rfc3339(expires_at_str) {
                let expires_at_utc = expires_at.with_timezone(&Utc);
                if expires_at_utc < Utc::now() {
                    return Err(StatusCode::NOT_FOUND); // Return 404 for expired pastes
                }
            }
        }
    
        // Check read password if required
        if let Some(ref stored_read_password) = paste.read_password {
            match &read_password {
                Some(provided) if provided == stored_read_password => {
                    // Password matches, continue
                }
                _ => return Err(StatusCode::FORBIDDEN), // Password required or incorrect
            }
        }
    
        Ok(Json(PasteContent {
            id: paste.id,
            title: paste.title,
            content: paste.content,
            created_at: paste.created_at,
        }))
    }
    
    /// DELETE /pastes/{id} - Delete a paste
    pub async fn delete_paste(
        State(state): State<AppState>,
        Path(id): Path<String>,
        headers: HeaderMap,
    ) -> Result<StatusCode, StatusCode> {
        // Get required management password from header
        let management_password = headers
            .get("X-Paste-Management-Password")
            .and_then(|h| h.to_str().ok())
            .map(|s| s.to_string());
    
        let password = match management_password {
            Some(p) => p,
            None => return Err(StatusCode::UNAUTHORIZED),
        };
    
        // First, fetch the paste to verify password
        let paste_result = sqlx::query_as::<_, PasteRow>(
            r#"
            SELECT id, title, content, created_at, expires_at,
                   management_password, read_password
            FROM pastebin
            WHERE id = ?
            "#
        )
        .bind(&id)
        .fetch_optional(&state.pool)
        .await;
    
        let paste = match paste_result {
            Ok(Some(p)) => p,
            Ok(None) => return Err(StatusCode::NOT_FOUND),
            Err(_) => return Err(StatusCode::INTERNAL_SERVER_ERROR),
        };
    
        // Verify management password
        match paste.management_password {
            Some(ref stored_password) => {
                // Password was set during creation, must match exactly
                if stored_password != &password {
                    return Err(StatusCode::UNAUTHORIZED); // Incorrect password
                }
            }
            None => {
                // No password was set during creation
                // Since OpenAPI spec requires the header, we'll allow deletion
                // if no password was set (header can be empty or any value)
                // This allows deletion of unprotected pastes
            }
        }
    
        // Delete the paste
        let result = sqlx::query("DELETE FROM pastebin WHERE id = ?")
            .bind(&id)
            .execute(&state.pool)
            .await;
    
        match result {
            Ok(_) => Ok(StatusCode::NO_CONTENT),
            Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
        }
    }
    
    .await?;
    println!("SQLite database initialized");
    println!("Database URL: {}", db_url);


    Ok(pool)
}

async fn create_paste(pool: &sqlx::SqlitePool, hash: &str, title: &str, content: &str, password: &str) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO pastebin (hash, title, content, password) VALUES (?, ?, ?, ?)")
    .bind(hash)
    .bind(title)
    .bind(content)
    .bind(password)
    .execute(pool)
    .await?;
    Ok(())
}


/// Generates a unique hash that does not already exist in the database.
/// Attempts up to `max_attempts` before failing.
pub async fn generate_unique_hash(pool: &sqlx::SqlitePool) -> Result<String, sqlx::Error> {
    let max_attempts = 10;

    for _ in 0..max_attempts {
        // Generate a random alphanumeric string, e.g. 8 characters
        let hash: String = rand::rng()
            .sample_iter(&Alphanumeric)
            .take(8)
            .map(char::from)
            .collect();

        // Check for uniqueness
        let result = sqlx::query_scalar::<_, Option<i64>>(
            "SELECT 1 FROM pastebin WHERE hash = ? LIMIT 1",
        )
            .bind(&hash)
            .fetch_optional(pool)
            .await?;

        // If not found in the table
        if result.is_none() {
            return Ok(hash);
        }
        // else, loop and try again
    }

    Err(sqlx::Error::RowNotFound)
}




#[tokio::main]
async fn main() {
    let app = Router::new().route("/", get(|| async { "Hello, World!" }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}


