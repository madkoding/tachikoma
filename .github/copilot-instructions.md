# TACHIKOMA-OS Copilot Instructions

## Arquitectura del Proyecto

TACHIKOMA-OS es un ecosistema de IA modular que consiste en:

## ⚠️ CONVENCIÓN DE NOMBRES ESTANDARIZADA

**Todos los nombres deben seguir el patrón `tachikoma-{servicio}`** para mantener consistencia:

| Elemento | Patrón | Ejemplo |
|----------|--------|---------|
| Carpeta | `tachikoma-{servicio}` | `tachikoma-voice/` |
| Cargo.toml `name` | `tachikoma-{servicio}` | `name = "tachikoma-voice"` |
| Servicio docker-compose | `tachikoma-{servicio}` | `tachikoma-voice:` |
| `container_name` | `tachikoma-{servicio}` | `container_name: tachikoma-voice` |
| Variables de entorno | `{SERVICIO}_SERVICE_URL` | `VOICE_SERVICE_URL` |

**Ejemplo correcto de servicio en docker-compose.yml:**
```yaml
tachikoma-voice:                    # ✅ Nombre del servicio = tachikoma-voice
  build:
    context: ./tachikoma-voice      # ✅ Carpeta = tachikoma-voice
    dockerfile: Dockerfile
  container_name: tachikoma-voice   # ✅ container_name = tachikoma-voice
```

### Servicios Core
- **tachikoma-backend**: API Gateway central + LLM Gateway en Rust/Axum (puerto 3000)
- **tachikoma-ui**: Interfaz de usuario en React/Vite (puerto 5173)
- **tachikoma-admin**: Panel de administración en React/Vite (puerto 5174)

### Microservicios Existentes
| Servicio | Puerto | Descripción |
|----------|--------|-------------|
| tachikoma-voice | 8100 | Síntesis de voz con Piper TTS |
| tachikoma-checklists | 3001 | Gestión de checklists |
| tachikoma-music | 3002 | Streaming de música YouTube |
| tachikoma-chat | 3003 | Conversaciones con LLM (via backend) |
| tachikoma-memory | 3004 | Memoria semántica GraphRAG (embeddings via backend) |
| tachikoma-agent | 3005 | Herramientas de agente IA |

### Microservicios Planeados
| Servicio | Puerto | Descripción |
|----------|--------|-------------|
| tachikoma-kanban | 3006 | Tableros Kanban |
| tachikoma-note | 3007 | Notas + transcripción de voz con IA |
| tachikoma-docs | 3008 | Documentos con IA (DOCX, XLSX, PPTX, embeddings via backend) |
| tachikoma-calendar | 3009 | Calendario + recordatorios |
| tachikoma-pomodoro | 3010 | Timer Pomodoro |
| tachikoma-image | 3011 | Galería de imágenes generadas por IA (via backend) |

### Servicios de Infraestructura (Docker)
| Servicio | Puerto | Descripción |
|----------|--------|-------------|
| SurrealDB | 8000 | Base de datos Graph + Vector |
| Searxng | 8080 | Motor de búsqueda privado |

### Servicios Externos (tachikoma-ollama)
| Servicio | Puerto | Descripción |
|----------|--------|-------------|
| Ollama | 11434 | Inferencia LLM local (proyecto independiente) |

## ⚠️ IMPORTANTE: LLM Gateway Pattern

**Todas las operaciones LLM deben pasar por tachikoma-backend.** Los microservicios NO deben conectarse directamente a Ollama.

### Endpoints LLM en backend (`/api/llm/*`)
| Endpoint | Método | Descripción |
|----------|--------|-------------|
| `/api/llm/health` | GET | Estado de Ollama y modelos disponibles |
| `/api/llm/embed` | POST | Generar embedding para un texto |
| `/api/llm/embed/batch` | POST | Generar embeddings para múltiples textos |
| `/api/llm/chat` | POST | Chat completo (no streaming) |
| `/api/llm/chat/stream` | POST | Chat con streaming SSE |
| `/api/llm/speculative/stream` | POST | Speculative decoding con streaming SSE |
| `/api/llm/generate` | POST | Generación de tokens raw |

### Model Tiers (configurados en backend)
| Tier | Modelo | Uso |
|------|--------|-----|
| Light | ministral-3:3b | Draft model para speculative decoding, respuestas rápidas |
| Standard | ministral-3:8b | Target model, uso general |
| Heavy | ministral-3:8b | Mismo que Standard (no hay modelo más pesado por ahora) |
| Embedding | nomic-embed-text | Embeddings vectoriales |

### Ejemplo: Microservicio usando backend como LLM gateway

```rust
// En el microservicio (ej: tachikoma-chat)
pub struct BackendLlmClient {
    client: reqwest::Client,
    base_url: String,  // BACKEND_URL, no OLLAMA_URL
}

impl BackendLlmClient {
    pub async fn chat(&self, messages: Vec<ChatMessage>, model: Option<&str>) -> Result<ChatResponse, String> {
        let url = format!("{}/api/llm/chat", self.base_url);
        let body = json!({ "messages": messages, "model": model });
        // ...
    }

    pub async fn embed(&self, text: &str) -> Result<Vec<f32>, String> {
        let url = format!("{}/api/llm/embed", self.base_url);
        // ...
    }
}
```

## Patrón de Proxy para Microservicios

### ⚠️ IMPORTANTE: El router de Axum con `.nest()` modifica el path

Cuando usas `.nest("/api", api_routes)` en Axum, el prefijo `/api` es **removido** del path antes de llegar al handler.

**Ejemplo:**
- Request entrante: `GET /api/music/playlists`
- Path en el handler: `/music/playlists` (sin `/api`)

### Cómo implementar un proxy a microservicio:

```rust
// En routes.rs - registrar las rutas del proxy
.route("/music", any(handlers::proxy_music))
.route("/music/*path", any(handlers::proxy_music))

// En proxy.rs - construir la URL correctamente
let path = request.uri().path();  // Esto será "/music/playlists"
// IMPORTANTE: Agregar /api de vuelta para el microservicio
let target_url = format!("{}/api{}{}", service_url, path, query);
// Resultado: "http://localhost:3002/api/music/playlists"
```

### Checklist para agregar un nuevo microservicio:

1. **Crear estructura del microservicio:**
   ```
   tachikoma-newservice/
   ├── Cargo.toml
   ├── Dockerfile
   ├── Dockerfile.dev
   ├── README.md
   └── src/
       ├── main.rs
       ├── config.rs
       ├── routes.rs
       ├── handlers.rs
       ├── models.rs
       └── backend_client.rs  # Si necesita acceso a datos
   ```

2. **Agregar configuración en `config.rs` del backend:**
   ```rust
   pub struct MicroservicesConfig {
       pub new_service_url: String,
   }
   ```

3. **Agregar variable de entorno:**
   - En `tasks.json`: `NEW_SERVICE_URL=http://127.0.0.1:PORT`
   - En `dev.sh`: agregar rebuild-newservice
   - En `docker-compose.yml`: definir el servicio
   - En `docker-compose.dev.yml`: agregar volumes de cache

4. **Crear handler en `handlers/proxy.rs`:**
   ```rust
   pub async fn proxy_new_service(
       State(state): State<Arc<AppState>>,
       request: Request,
   ) -> Result<Response, StatusCode> {
       debug!("Proxying new_service request: {}", request.uri().path());
       proxy_to_service(
           &state.microservices_config.new_service_url,
           "new_service",
           request,
       ).await
   }
   ```

4. **Registrar rutas en `routes.rs`:**
   ```rust
   .route("/new_service", any(handlers::proxy_new_service))
   .route("/new_service/*path", any(handlers::proxy_new_service))
   ```

5. **El microservicio debe escuchar en `/api/...`:**
   - Las rutas del microservicio deben incluir el prefijo `/api`
   - Ejemplo: `/api/new_service/endpoint`

## Debugging del Backend

### Verificar qué binario está corriendo:

```bash
# Ver fecha del binario
ls -la tachikoma-backend/target/debug/tachikoma-backend

# Ver proceso y hora de inicio
ps aux | grep tachikoma-backend

# Verificar build info via health endpoint
curl http://localhost:3000/api/health | jq '.build_info'
```

### El health endpoint incluye:
- `git_hash`: Hash corto del commit
- `build_time`: Timestamp de compilación
- `rust_version`: Versión de Rust usada

Esto ayuda a identificar si el binario en ejecución corresponde al código actual.

### Forzar recompilación:

```bash
# Limpiar fingerprint y recompilar
rm -rf target/debug/.fingerprint/tachikoma-backend*
cargo build

# O usar la tarea de VS Code
# "🔨 Rebuild Backend (Clean)"
```

## Estructura de Tareas de VS Code

- **🐳 Docker Services**: Levanta SurrealDB, Ollama, Searxng, Voice, Music
- **🦀 Backend (Rust)**: Ejecuta tachikoma-backend con cargo watch
- **⚛️ User UI (Vite)**: Inicia tachikoma-ui
- **🔧 Admin UI (Vite)**: Inicia tachikoma-admin
- **🔨 Rebuild Backend (Clean)**: Limpia cache y recompila desde cero
- **🎵 Rebuild Music Service**: Reconstruye el contenedor de música

### ⚠️ IMPORTANTE: NO iniciar servicios manualmente por terminal

**NUNCA** ejecutes comandos como:
```bash
# ❌ INCORRECTO - Esto interfiere con los tasks de VS Code
cargo run
./target/debug/tachikoma-backend
cargo watch -x run
```

**SIEMPRE** usa los tasks de VS Code:
- Si el task "🦀 Backend (after Docker)" ya está corriendo, cargo watch detectará los cambios automáticamente
- Si necesitas reiniciar, usa el task "🔨 Rebuild Backend (Clean)"
- Para ver logs, usa la terminal del task en VS Code

Si ejecutas comandos manuales:
1. Pisas el proceso del task
2. Los logs se pierden en múltiples terminales
3. El cargo watch deja de funcionar
4. Puedes tener múltiples instancias compitiendo por el mismo puerto

## Desarrollo Rápido de Microservicios Docker

### ⚡ FAST DEV MODE (3-5x más rápido)

Para desarrollo, usa `docker-compose.dev.yml` que proporciona:

| Optimización | Beneficio |
|--------------|-----------|
| Debug builds (sin `--release`) | ~30% más rápido |
| mold linker | 2-3x más rápido en linking |
| Cargo cache persistente | Dependencias compilan UNA vez |

### Comandos de desarrollo rápido:

```bash
# Iniciar todos los servicios Docker en modo dev
./dev.sh docker-dev

# Reconstruir un servicio específico (rápido)
./dev.sh rebuild-voice
./dev.sh rebuild-music
./dev.sh rebuild-checklists

# Limpiar cache si hay problemas
./dev.sh clean-cache
```

### Diferencia release vs debug:

| Modo | Velocidad Build | Rendimiento Runtime | Uso |
|------|-----------------|--------------------|----|
| `debug` | Rápido (~30s-1min) | Más lento | **Desarrollo** |
| `--release` | Lento (~3-5min) | Óptimo | **Producción** |

Para producción, usar los Dockerfile normales (sin `.dev`).

## Patrones de Código

### Servicios Rust/Axum (microservicios):

```rust
// Rutas siempre bajo /api
let app = Router::new()
    .route("/api/service/endpoint", get(handler))
    .with_state(state);
```

### Frontend (React/Vite):

```typescript
// El proxy de Vite redirige /api/* a localhost:3000
const response = await fetch('/api/music/playlists');
```

## Variables de Entorno Requeridas

### tachikoma-backend:
- `DATABASE_URL`: WebSocket URL de SurrealDB
- `DATABASE_USER`: Usuario de SurrealDB
- `DATABASE_PASS`: Contraseña de SurrealDB
- `OLLAMA_URL`: URL del servidor Ollama
- `SEARXNG_URL`: URL del servidor Searxng
- `VOICE_SERVICE_URL`: URL del servicio de voz
- `MUSIC_SERVICE_URL`: URL del servicio de música
- `RUST_LOG`: Nivel de logging (debug, info, warn, error)

## Optimización de Builds con cargo-chef

Todos los microservicios Rust usan **cargo-chef** para acelerar builds sucesivos en Docker.

### Patrón de Dockerfile con cargo-chef:

```dockerfile
# Stage 1: Chef planner
FROM rust:1.83-slim AS chef
RUN cargo install cargo-chef --locked
WORKDIR /app

# Stage 2: Prepare recipe
FROM chef AS planner
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
RUN cargo chef prepare --recipe-path recipe.json

# Stage 3: Build dependencies (CACHED!)
FROM chef AS builder
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json

# Build app (solo recompila código que cambió)
COPY src ./src
RUN cargo build --release
```

### Beneficios:
- **Cache de dependencias**: Las dependencias se compilan una vez y se cachean
- **Builds incrementales**: Solo recompila tu código, no las dependencias
- **Compatible**: Funciona con docker compose antiguo (sin BuildKit)

### Al agregar un nuevo microservicio Rust:
1. Usar el patrón de 3 stages: chef → planner → builder
2. Instalar cargo-chef en el stage `chef`
3. Usar `cargo chef prepare` para generar recipe.json
4. Usar `cargo chef cook` para compilar dependencias

## SurrealDB v4.1: Configuración y Compatibilidad

### ⚠️ IMPORTANTE: Usar SurrealDB versión 4.1

El proyecto usa **SurrealDB v4.1** en el servidor (`surrealdb/surrealdb:v4.1.0`) y el crate `surrealdb = "4.1"` en los clientes Rust. Cliente y servidor deben ser de la misma versión mayor: el protocolo y SurrealQL cambian entre versiones mayores.

### 📋 Resumen de Consideraciones Críticas

| Problema | Solución |
|----------|----------|
| **FIELD id en SCHEMAFULL** | **NO definir** - SurrealDB maneja IDs automáticamente |
| Conexión WebSocket | Quitar prefijo `ws://` de la URL |
| Schema idempotente | `DEFINE ... OVERWRITE` (redefinir sin `OVERWRITE` da error "already exists") |
| Tablas de relaciones | `DEFINE TABLE ... TYPE RELATION IN a OUT b` (`RELATE` falla en una tabla NORMAL) |
| Campos `object` con contenido libre | `TYPE object FLEXIBLE` (en SCHEMAFULL las claves anidadas no definidas dan error) |
| Record IDs | `surrealdb::types::RecordId` para leer, convertir a `Uuid` |
| Structs que se leen o se enlazan | `#[derive(SurrealValue)]`, no `serde::Deserialize` |
| Record ID dinámico en SQL | `type::record('tabla', $id)` (`type::thing` ya no existe) |
| `UPDATE` de un registro inexistente | No lo crea: usar `UPSERT` si debe crearlo |
| `math::max` sin filas | Devuelve `-inf`: usar `ORDER BY ... DESC LIMIT 1` |
| Tabla no definida | `SELECT` falla con "table does not exist": definir todas las tablas al arrancar |
| Valores opcionales vacíos | Usar `NONE`, NO `null` |
| `.create().content()` con ID | NO incluir `id` en el struct content |
| `DELETE` no devuelve registro | Verificar existencia antes de eliminar |

### Versiones requeridas:

| Componente | Versión | Notas |
|------------|---------|-------|
| SurrealDB Server (Docker) | `surrealdb/surrealdb:v4.1.0` | En docker-compose.yml |
| Cliente Rust | `surrealdb = "4.1"` | En `[workspace.dependencies]` del Cargo.toml raíz |
| Storage Engine | `surrealkv:///data/neuro-v4.db` | `file:` ya no existe en 4.x |

### Configuración en docker-compose.yml:

```yaml
surrealdb:
  image: surrealdb/surrealdb:v4.1.0  # ⚠️ Fijar versión, NO usar :latest
  user: root
  command: start --bind 0.0.0.0:8000 --user root --pass secret --log info surrealkv:///data/neuro-v4.db
  healthcheck:
    # La imagen 4.x no trae curl
    test: ["CMD", "/surreal", "isready", "--endpoint", "http://localhost:8000"]
```

### Configuración en Cargo.toml:

```toml
# Cargo.toml raíz
[workspace.dependencies]
surrealdb = "4.1"

# Cargo.toml de cada crate
[dependencies]
surrealdb = { workspace = true }
```

Sin la feature `kv-mem`: los servicios solo se conectan por WebSocket y no usan el motor embebido.

### Conexión al WebSocket - Quitar prefijo ws://

El cliente `Surreal::new::<Ws>` espera solo `host:port`, sin el esquema `ws://`:

```rust
pub async fn connect(config: &Config) -> Result<Self, Box<dyn std::error::Error>> {
    // ⚠️ IMPORTANTE: Quitar el prefijo ws:// de la URL
    let db_url = config.database_url
        .replace("ws://", "")
        .replace("wss://", "");

    let client = Surreal::new::<Ws>(&db_url).await?;
    client
        .signin(Root {
            username: user.to_string(),
            password: pass.to_string(),
        })
        .await?;
    // ...
}
```

### ⚠️ CRÍTICO: NO definir FIELD id en tablas SCHEMAFULL

SurrealDB maneja automáticamente el `id` de los records. Si defines `DEFINE FIELD id ON table TYPE string`, causarás un conflicto cuando intentes hacer UPDATE o CREATE:

```rust
// ❌ INCORRECTO
let schema = r#"
    DEFINE TABLE OVERWRITE conversation SCHEMAFULL;
    DEFINE FIELD OVERWRITE id ON conversation TYPE string;  -- ❌ NO HACER ESTO
"#;

// ✅ CORRECTO - Dejar que SurrealDB maneje el id automáticamente
let schema = r#"
    DEFINE TABLE OVERWRITE conversation SCHEMAFULL;
    DEFINE FIELD OVERWRITE title ON conversation TYPE option<string>;
    DEFINE FIELD OVERWRITE created_at ON conversation TYPE datetime;
"#;
```

### Sintaxis de Schema: OVERWRITE, TYPE RELATION y FLEXIBLE

El schema se ejecuta en cada arranque. En 4.x, volver a definir una tabla, campo o índice que ya existe da error, así que cada `DEFINE` lleva `OVERWRITE` (mantiene los datos y los campos de la tabla):

```rust
let schema = [
    "DEFINE TABLE OVERWRITE memory SCHEMAFULL",
    "DEFINE FIELD OVERWRITE content ON memory TYPE string",
    // Objeto con claves libres: sin FLEXIBLE, una clave no definida da error
    "DEFINE FIELD OVERWRITE metadata ON memory TYPE object FLEXIBLE",
    "DEFINE INDEX OVERWRITE memory_type_idx ON memory FIELDS memory_type",

    // Tabla de aristas para RELATE
    "DEFINE TABLE OVERWRITE related_to SCHEMAFULL TYPE RELATION IN memory OUT memory",
    "DEFINE FIELD OVERWRITE in ON related_to TYPE record<memory>",
    "DEFINE FIELD OVERWRITE out ON related_to TYPE record<memory>",
];
```

`FLEXIBLE` va después del tipo (`TYPE object FLEXIBLE`).

### Manejo de Record IDs con RecordId

SurrealDB devuelve los IDs como `surrealdb::types::RecordId` (`table` y `key` públicos). Los structs que se leen con `.take()` o se enlazan con `.bind()` derivan `SurrealValue`:

```rust
use surrealdb::types::{RecordId, RecordIdKey, SurrealValue};

// Struct para deserializar desde DB
#[derive(SurrealValue)]
struct PlaylistRecord {
    id: RecordId,  // ⚠️ Usar RecordId, no Uuid
    name: String,
    #[surreal(default)]
    song_count: i32,
}

// Helper para convertir RecordId a UUID
fn record_id_to_uuid(id: &RecordId) -> Option<Uuid> {
    match &id.key {
        RecordIdKey::String(s) => Uuid::parse_str(s).ok(),
        RecordIdKey::Uuid(u) => Some(u.into_inner()),
        _ => None,
    }
}
```

Los atributos de serde no aplican: usar `#[surreal(rename = "...")]`, `#[surreal(default)]` o `#[surreal(default = "funcion")]`. Un campo que no es `Option` y puede faltar en el registro necesita `#[surreal(default)]`.

Las conversiones numéricas son estrictas: un `f64` no se lee desde un `int` (definir el campo como `TYPE float` para que la base lo convierta), y un `Option<T>` se lee desde `NONE` pero no desde `null`.

### Queries con Record IDs:

```rust
// ✅ CORRECTO - Record ID dinámico con type::record y bind
client
    .query("SELECT * FROM type::record('playlist', $id)")
    .bind(("id", id.to_string()))
    .await?;

// ✅ También válido - Sintaxis directa con backticks
let query = format!("SELECT * FROM playlist:`{}`", id);

// Para crear relaciones (graph edges), enlazar RecordId:
client
    .query("RELATE $from->related_to->$to SET created_at = time::now()")
    .bind(("from", RecordId::new("memory", from_id.to_string())))
    .bind(("to", RecordId::new("memory", to_id.to_string())))
    .await?;
```

### ⚠️ UPDATE no crea registros: usar UPSERT

En 4.x, `UPDATE tabla:id` sobre un registro que no existe no hace nada. Si el registro debe crearse cuando falta, usar `UPSERT`:

```rust
let sql = r#"UPSERT type::record('conversation', $id) SET
        title = $title,
        updated_at = time::now()
    "#;
```

### ⚠️ Máximo de una columna: no usar math::max con GROUP ALL

Con 0 filas, `SELECT math::max(x) AS max_order ... GROUP ALL` devuelve `-inf`, que no se puede leer como entero:

```rust
// ✅ CORRECTO - Sin filas no devuelve nada (None)
"SELECT column_order AS max_order FROM kanban_column WHERE board_id = $id ORDER BY max_order DESC LIMIT 1"
```

### ⚠️ Usar NONE en lugar de null para campos Option

Los campos `option<T>` aceptan `NONE`, no `null`:

```rust
// ❌ INCORRECTO - Causa error "expected option<datetime>"
let query = format!(r#"
    CREATE checklist:`{}` SET
        title = $title,
        last_reminded = null
"#, id);

// ✅ CORRECTO - Usar NONE para valores opcionales vacíos
let query = format!(r#"
    CREATE checklist:`{}` SET
        title = $title,
        last_reminded = NONE
"#, id);
```

Desde Rust, un `Option::None` enlazado con `.bind()` se envía como `NONE`.

### Timestamps

Usar `time::now()` en el SQL o enlazar un `chrono::DateTime<Utc>` (implementa `SurrealValue` como `datetime`):

```rust
let query = r#"
    CREATE type::record('checklist', $id) SET
        title = $title,
        created_at = time::now(),
        updated_at = time::now()
"#;
```

### ⚠️ NO pasar ID en content al usar .create()

Cuando usas `.create(("table", id)).content(data)` o `CONTENT $record`, NO incluyas el `id` en el struct de data. Usar un struct sin `id` o SQL con `SET`:

```rust
// ✅ CORRECTO - SQL query sin ID en el contenido
client
    .query("CREATE type::record('checklist', $id) SET title = $title, priority = $priority")
    .bind(("id", id.to_string()))
    .bind(("title", data.title))
    .bind(("priority", data.priority))
    .await?;
```

### ⚠️ DELETE no devuelve el registro eliminado

`DELETE` devuelve array vacío, no el registro eliminado. Verificar existencia antes:

```rust
pub async fn delete_checklist(&self, id: Uuid) -> Result<bool, Error> {
    // Primero verificar si existe
    if self.get_checklist(id).await?.is_none() {
        return Ok(false);
    }

    // Luego eliminar
    self.client
        .query("DELETE type::record('checklist', $id)")
        .bind(("id", id.to_string()))
        .await?;

    Ok(true)
}
```

### Patrón recomendado: SQL queries vs API builder

Preferir SQL queries directas con bindings sobre el API builder:

```rust
let mut result = client
    .query(r#"
        CREATE type::record('checklist', $id) SET
            title = $title,
            description = $description,
            priority = $priority,
            created_at = time::now(),
            updated_at = time::now()
    "#)
    .bind(("id", id.to_string()))
    .bind(("title", data.title))
    .bind(("description", data.description))
    .bind(("priority", data.priority.unwrap_or(3)))
    .await?;

let record: Option<ChecklistRecord> = result.take(0)?;
```

### Patrón completo: Structs Record para deserialización

Usar structs separados para DB (con `RecordId` y `SurrealValue`) y aplicación (con `Uuid` y serde):

```rust
use chrono::{DateTime, Utc};
use surrealdb::types::{RecordId, SurrealValue};
use uuid::Uuid;

// Struct para deserializar desde SurrealDB
#[derive(Debug, Clone, SurrealValue)]
pub struct ChecklistRecord {
    pub id: RecordId,  // SurrealDB devuelve RecordId
    pub title: String,
    pub description: Option<String>,
    pub priority: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// Struct para uso en la aplicación (JSON hacia los frontends)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checklist {
    pub id: Uuid,  // Aplicación usa Uuid
    pub title: String,
    pub description: Option<String>,
    pub priority: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<ChecklistRecord> for Checklist {
    fn from(record: ChecklistRecord) -> Self {
        Checklist {
            id: record_id_to_uuid(&record.id).unwrap_or_default(),
            title: record.title,
            description: record.description,
            priority: record.priority,
            created_at: record.created_at,
            updated_at: record.updated_at,
        }
    }
}

// Uso en queries
pub async fn get_all(&self) -> Result<Vec<Checklist>, Error> {
    let mut result = self
        .client
        .query("SELECT * FROM checklist ORDER BY created_at DESC")
        .await?;
    let records: Vec<ChecklistRecord> = result.take(0)?;
    Ok(records.into_iter().map(Checklist::from).collect())
}
```
