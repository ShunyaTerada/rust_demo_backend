use axum::{
    extract::{ Path, State },
    http::{ StatusCode},
    routing::{get, patch },
    Json, Router,
};

use serde::{ Deserialize, Serialize};
use serde_json::json;

use sqlx::{postgres::PgPoolOptions, PgPool, Postgres, QueryBuilder};

use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    dotenv::dotenv().expect("Failed to read .env file");

    let server_address = std::env::var("SERVER_ADDRESS").unwrap_or("127.0.0.1:3000".to_owned());
    let database_url = std::env::var("DATABASE_URL").expect(" not found in the env file");

    let db_pool = PgPoolOptions::new()
        .max_connections(16)
        .connect(&database_url)
        .await
        .expect("Can't connect to database");

    let listener = TcpListener::bind(server_address)
        .await
        .expect("Failed to bind the server address");

    println!("listening on {}", listener.local_addr().unwrap());

    let app = Router::new()
        .route("/", get(|| async { "Hello, World!" }))
        .route("/tasks", get(get_tasks).post(create_task))
        .route("/tasks/{task_id}", patch(update_task).delete(delete_task))
        .with_state(db_pool);

    axum::serve(listener, app).await.expect("Failed to run server");
}

#[derive(Serialize)]
struct TaskRow {
    task_id: i32,
    name: String,
    priority: Option<i32>,
}
async fn get_tasks(
    State(pg_pool): State<PgPool>,
) -> Result<(StatusCode, String), (StatusCode, String)>{
    let rows = sqlx::query_as!(TaskRow, "SELECT * FROM tasks ORDER BY task_id")
        .fetch_all(&pg_pool)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({ "success": false, "message": e.to_string()}).to_string(),
            )
        })?;

    Ok((
        StatusCode::OK,
        json!({ "success": true, "data": rows }).to_string(),
        ))
}

#[derive(Deserialize)]
struct CreateTaskReq {
    name:String,
    priority: Option<i32>,
}

#[derive(Serialize)]
struct CreateTaskRow {
    task_id: i32,
}

async fn create_task(
    State(pg_pool): State<PgPool>,
    Json(task): Json<CreateTaskReq>,
) -> Result<(StatusCode, String), (StatusCode, String)>{
    let row = sqlx::query_as!(
        CreateTaskRow,
        "INSERT INTO tasks(name, priority) VALUES ($1, $2) RETURNING task_id",
        task.name,
        task.priority
    )
    .fetch_one(&pg_pool)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({"success": false, "message": e.to_string()}).to_string(),
            )
    })?;

    Ok((
        StatusCode::CREATED,
        json!({ "success": true, "data": row }).to_string(),
        ))
}

#[derive(Deserialize)]
struct UpdateTaskReq {
    name: Option<String>,
    priority: Option<i32>,
}

async fn update_task(
    State(pg_pool): State<PgPool>,
    Path(task_id): Path<i32>,
    Json(task): Json<UpdateTaskReq>,
) -> Result<(StatusCode, String), (StatusCode, String)> {
    let mut qb : QueryBuilder<Postgres> = QueryBuilder::new("UPDATE tasks SET task_id = ");
    qb.push_bind(task_id);

    if let Some(name) = task.name {
        qb.push(", name = ");
        qb.push_bind(name);
    }

    if let Some(priority) = task.priority {
        qb.push(", priority = ");
        qb.push_bind(priority);
    }

    qb.push(" WHERE task_id = ");
    qb.push_bind(task_id);

    qb.build()
        .execute(&pg_pool)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({ "success": false, "message": e.to_string()}).to_string(),
                )
        })?;

    Ok((StatusCode::OK, json!({ "success": true }).to_string()))


}

async fn delete_task(
    State(pg_pool): State<PgPool>,
    Path(task_id): Path<i32>,
) -> Result<(StatusCode, String), (StatusCode, String)>{
    sqlx::query!("DELETE FROM tasks WHERE task_id = $1", task_id)
    .execute(&pg_pool)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({ "success": false, "message": e.to_string()}).to_string(),
            )
    })?;

    Ok((StatusCode::OK, json!({ "success": true }).to_string()))
}
