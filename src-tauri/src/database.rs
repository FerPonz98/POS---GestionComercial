use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use password_hash::SaltString;
use rand_core::OsRng;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
// =========================================================
// CONEXIÓN E INICIALIZACIÓN DE BASE DE DATOS
// =========================================================

pub fn init_db(app: &AppHandle) -> Result<(), String> {
    let app_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Error obteniendo carpeta de datos: {}", e))?;

    fs::create_dir_all(&app_dir)
        .map_err(|e| format!("Error creando carpeta de datos: {}", e))?;

    let db_path = app_dir.join("gestion_comercial.db");

    let conn = Connection::open(&db_path)
        .map_err(|e| format!("Error abriendo base de datos: {}", e))?;

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

    let schema_path = manifest_dir
        .parent()
        .ok_or_else(|| "No se pudo obtener la carpeta raíz del proyecto".to_string())?
        .join("database")
        .join("schema.sql");

    if !schema_path.exists() {
        return Err(format!(
            "No se encontró schema.sql en: {}",
            schema_path.display()
        ));
    }

    let schema = fs::read_to_string(&schema_path)
        .map_err(|e| format!("Error leyendo schema.sql: {}", e))?;

    conn.execute_batch(&schema)
        .map_err(|e| format!("Error ejecutando schema.sql: {}", e))?;

    asegurar_tablas_usuarios_roles_permisos_logs(&conn)?;

    conn.execute_batch(
        "
        ALTER TABLE configuracion_negocio
        ADD COLUMN color_texto TEXT NOT NULL DEFAULT '#ffffff';
        ",
    )
    .ok();

    conn.execute_batch(
        "
        ALTER TABLE configuracion_negocio
        ADD COLUMN color_menu_item TEXT NOT NULL DEFAULT '#1e293b';
        ",
    )
    .ok();

    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS inventario_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nombre TEXT NOT NULL,
            descripcion TEXT,
            codigo TEXT,
            categoria TEXT,
            unidad TEXT NOT NULL DEFAULT 'unidad',
            costo_compra REAL NOT NULL DEFAULT 0,
            stock_actual REAL NOT NULL DEFAULT 0,
            stock_minimo REAL NOT NULL DEFAULT 0,
            imagen TEXT,
            estado TEXT NOT NULL DEFAULT 'activo',
            fecha_creacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            fecha_actualizacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        ",
    )
    .map_err(|e| format!("Error creando tabla inventario_items: {}", e))?;

    conn.execute(
        "
        INSERT OR IGNORE INTO configuracion_negocio (
            id,
            nombre_negocio,
            direccion,
            telefono,
            correo,
            logo,
            moneda,
            impuesto,
            qr_activo,
            color_principal,
            color_secundario,
            color_texto,
            color_menu_item,
            modo_tema
        ) VALUES (
            1,
            'Mi Negocio',
            '',
            '',
            '',
            '',
            'Bs',
            0,
            1,
            '#0080ff',
            '#111827',
            '#ffffff',
            '#1e293b',
            'claro'
        )
        ",
        [],
    )
    .map_err(|e| format!("Error insertando configuración inicial: {}", e))?;

    Ok(())
}

fn get_connection(app: &AppHandle) -> Result<Connection, String> {
    let app_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Error obteniendo carpeta de datos: {}", e))?;

    let db_path = app_dir.join("gestion_comercial.db");

    Connection::open(&db_path).map_err(|e| format!("Error abriendo base de datos: {}", e))
}

#[tauri::command]
pub fn probar_db(app: AppHandle) -> Result<String, String> {
    init_db(&app)?;
    Ok("Base de datos creada correctamente".to_string())
}

// =========================================================
// USUARIOS / ROLES / PERMISOS / LOGS
// =========================================================

#[derive(Debug, Serialize)]
pub struct UsuarioActual {
    pub id: i64,
    pub nombre: String,
    pub usuario: String,
    pub rol_id: i64,
    pub rol: String,
}

#[derive(Debug, Serialize)]
pub struct Usuario {
    pub id: i64,
    pub nombre: String,
    pub usuario: String,
    pub rol_id: i64,
    pub rol: String,
    pub estado: String,
    pub ultimo_acceso: Option<String>,
    pub fecha_creacion: String,
    pub correo: Option<String>,
    pub telefono: Option<String>,
    pub documento: Option<String>,
    pub cargo: Option<String>,
    pub observaciones: Option<String>,
    pub fecha_expiracion: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Rol {
    pub id: i64,
    pub nombre: String,
    pub descripcion: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Permiso {
    pub id: Option<i64>,
    pub rol_id: i64,
    pub modulo: String,
    pub puede_ver: i64,
    pub puede_crear: i64,
    pub puede_editar: i64,
    pub puede_eliminar: i64,
}

#[derive(Debug, Deserialize)]
pub struct UsuarioPayload {
    pub id: Option<i64>,
    pub nombre: String,
    pub usuario: String,
    pub password: Option<String>,
    pub rol_id: i64,
    pub estado: Option<String>,
    pub correo: Option<String>,
    pub telefono: Option<String>,
    pub documento: Option<String>,
    pub cargo: Option<String>,
    pub observaciones: Option<String>,
    pub fecha_expiracion: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoginPayload {
    pub usuario: String,
    pub password: String,
}

fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);

    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|e| format!("Error cifrando contraseña: {}", e))
}

fn verificar_password(password: &str, password_hash: &str) -> Result<bool, String> {
    let parsed_hash =
        PasswordHash::new(password_hash).map_err(|e| format!("Hash inválido: {}", e))?;

    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok())
}

fn columna_existe(conn: &Connection, tabla: &str, columna: &str) -> Result<bool, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({})", tabla))
        .map_err(|e| format!("Error leyendo estructura de {}: {}", tabla, e))?;

    let columnas = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| format!("Error consultando columnas de {}: {}", tabla, e))?
        .collect::<Result<Vec<String>, _>>()
        .map_err(|e| format!("Error procesando columnas de {}: {}", tabla, e))?;

    Ok(columnas.iter().any(|item| item == columna))
}


fn limpiar_permisos_duplicados(conn: &Connection) -> Result<(), String> {
    conn.execute(
        "
        DELETE FROM permisos
        WHERE id NOT IN (
            SELECT MIN(id)
            FROM permisos
            GROUP BY rol_id, modulo
        )
        ",
        [],
    )
    .map_err(|e| format!("Error limpiando permisos duplicados: {}", e))?;

    Ok(())
}

fn crear_indice_unico_permisos(conn: &Connection) -> Result<(), String> {
    conn.execute(
        "
        CREATE UNIQUE INDEX IF NOT EXISTS idx_permisos_rol_modulo_unique
        ON permisos (rol_id, modulo)
        ",
        [],
    )
    .map_err(|e| format!("Error creando índice único de permisos: {}", e))?;

    Ok(())
}


fn insertar_permiso_si_no_existe(
    conn: &Connection,
    rol_id: i64,
    modulo: &str,
    puede_ver: i64,
    puede_crear: i64,
    puede_editar: i64,
    puede_eliminar: i64,
) -> Result<(), String> {
    conn.execute(
        "
        INSERT OR IGNORE INTO permisos (
            rol_id,
            modulo,
            puede_ver,
            puede_crear,
            puede_editar,
            puede_eliminar
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
        ",
        params![
            rol_id,
            modulo,
            puede_ver,
            puede_crear,
            puede_editar,
            puede_eliminar
        ],
    )
    .map_err(|e| format!("Error insertando permiso {}: {}", modulo, e))?;

    Ok(())
}

fn asegurar_tablas_usuarios_roles_permisos_logs(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS roles (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nombre TEXT NOT NULL UNIQUE,
            descripcion TEXT NOT NULL DEFAULT ''
        );

        CREATE TABLE IF NOT EXISTS usuarios (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nombre TEXT NOT NULL,
            usuario TEXT NOT NULL UNIQUE,
            password_hash TEXT NOT NULL DEFAULT '',
            rol_id INTEGER NOT NULL DEFAULT 1,
            estado TEXT NOT NULL DEFAULT 'activo',
            ultimo_acceso TEXT,
            fecha_creacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            fecha_actualizacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (rol_id) REFERENCES roles(id)
        );

        CREATE TABLE IF NOT EXISTS permisos (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            rol_id INTEGER NOT NULL,
            modulo TEXT NOT NULL,
            puede_ver INTEGER NOT NULL DEFAULT 0,
            puede_crear INTEGER NOT NULL DEFAULT 0,
            puede_editar INTEGER NOT NULL DEFAULT 0,
            puede_eliminar INTEGER NOT NULL DEFAULT 0,
            UNIQUE(rol_id, modulo),
            FOREIGN KEY (rol_id) REFERENCES roles(id)
        );

        CREATE TABLE IF NOT EXISTS logs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            usuario_id INTEGER,
            accion TEXT NOT NULL,
            modulo TEXT NOT NULL,
            descripcion TEXT NOT NULL,
            fecha TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (usuario_id) REFERENCES usuarios(id)
        );
        ",
    )
    .map_err(|e| format!("Error creando tablas usuarios/roles/permisos/logs: {}", e))?;

    if !columna_existe(conn, "usuarios", "correo")? {
        conn.execute("ALTER TABLE usuarios ADD COLUMN correo TEXT", [])
            .map_err(|e| format!("Error agregando correo: {}", e))?;
    }

    if !columna_existe(conn, "usuarios", "telefono")? {
        conn.execute("ALTER TABLE usuarios ADD COLUMN telefono TEXT", [])
            .map_err(|e| format!("Error agregando telefono: {}", e))?;
    }

    if !columna_existe(conn, "usuarios", "documento")? {
        conn.execute("ALTER TABLE usuarios ADD COLUMN documento TEXT", [])
            .map_err(|e| format!("Error agregando documento: {}", e))?;
    }

    if !columna_existe(conn, "usuarios", "cargo")? {
        conn.execute("ALTER TABLE usuarios ADD COLUMN cargo TEXT", [])
            .map_err(|e| format!("Error agregando cargo: {}", e))?;
    }

    if !columna_existe(conn, "usuarios", "observaciones")? {
        conn.execute("ALTER TABLE usuarios ADD COLUMN observaciones TEXT", [])
            .map_err(|e| format!("Error agregando observaciones: {}", e))?;
    }

    if !columna_existe(conn, "usuarios", "fecha_expiracion")? {
        conn.execute("ALTER TABLE usuarios ADD COLUMN fecha_expiracion TEXT", [])
            .map_err(|e| format!("Error agregando fecha_expiracion: {}", e))?;
    }

    conn.execute(
        "INSERT OR IGNORE INTO roles (id, nombre, descripcion) VALUES (?1, ?2, ?3)",
        params![1, "Administrador", "Acceso total al sistema"],
    )
    .map_err(|e| format!("Error creando rol Administrador: {}", e))?;

    conn.execute(
        "INSERT OR IGNORE INTO roles (id, nombre, descripcion) VALUES (?1, ?2, ?3)",
        params![2, "Cajero", "Ventas, cobros y caja"],
    )
    .map_err(|e| format!("Error creando rol Cajero: {}", e))?;

    conn.execute(
        "INSERT OR IGNORE INTO roles (id, nombre, descripcion) VALUES (?1, ?2, ?3)",
        params![3, "Inventario", "Productos, stock e inventario"],
    )
    .map_err(|e| format!("Error creando rol Inventario: {}", e))?;

    conn.execute(
        "INSERT OR IGNORE INTO roles (id, nombre, descripcion) VALUES (?1, ?2, ?3)",
        params![4, "Supervisor", "Reportes, ventas y movimientos"],
    )
    .map_err(|e| format!("Error creando rol Supervisor: {}", e))?;

    limpiar_permisos_duplicados(conn)?;
    crear_indice_unico_permisos(conn)?;

    let permisos_admin = [
        ("dashboard", 1, 1, 1, 1),
        ("pos", 1, 1, 1, 1),
        ("productos", 1, 1, 1, 1),
        ("inventario", 1, 1, 1, 1),
        ("caja", 1, 1, 1, 1),
        ("reportes", 1, 1, 1, 1),
        ("usuarios", 1, 1, 1, 1),
        ("configuracion", 1, 1, 1, 1),
    ];

    for (modulo, ver, crear, editar, eliminar) in permisos_admin {
        insertar_permiso_si_no_existe(conn, 1, modulo, ver, crear, editar, eliminar)?;
    }

    let permisos_cajero = [
        ("dashboard", 1, 0, 0, 0),
        ("pos", 1, 1, 1, 0),
        ("productos", 1, 0, 0, 0),
        ("inventario", 1, 0, 0, 0),
        ("caja", 1, 1, 1, 0),
        ("reportes", 0, 0, 0, 0),
        ("usuarios", 0, 0, 0, 0),
        ("configuracion", 0, 0, 0, 0),
    ];

    for (modulo, ver, crear, editar, eliminar) in permisos_cajero {
        insertar_permiso_si_no_existe(conn, 2, modulo, ver, crear, editar, eliminar)?;
    }

    let permisos_inventario = [
        ("dashboard", 1, 0, 0, 0),
        ("pos", 0, 0, 0, 0),
        ("productos", 1, 1, 1, 0),
        ("inventario", 1, 1, 1, 0),
        ("caja", 0, 0, 0, 0),
        ("reportes", 0, 0, 0, 0),
        ("usuarios", 0, 0, 0, 0),
        ("configuracion", 0, 0, 0, 0),
    ];

    for (modulo, ver, crear, editar, eliminar) in permisos_inventario {
        insertar_permiso_si_no_existe(conn, 3, modulo, ver, crear, editar, eliminar)?;
    }

    let permisos_supervisor = [
        ("dashboard", 1, 0, 0, 0),
        ("pos", 1, 0, 0, 0),
        ("productos", 1, 0, 0, 0),
        ("inventario", 1, 0, 0, 0),
        ("caja", 1, 0, 0, 0),
        ("reportes", 1, 0, 0, 0),
        ("usuarios", 0, 0, 0, 0),
        ("configuracion", 0, 0, 0, 0),
    ];

    for (modulo, ver, crear, editar, eliminar) in permisos_supervisor {
        insertar_permiso_si_no_existe(conn, 4, modulo, ver, crear, editar, eliminar)?;
    }

    let existe_admin: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM usuarios WHERE usuario = 'admin'",
            [],
            |row| row.get(0),
        )
        .map_err(|e| format!("Error verificando admin: {}", e))?;

    if existe_admin == 0 {
        let password_hash = hash_password("admin")?;

        conn.execute(
            "
            INSERT INTO usuarios (
                id,
                nombre,
                usuario,
                password_hash,
                rol_id,
                estado,
                fecha_creacion,
                fecha_actualizacion
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
            ",
            params![1, "Administrador", "admin", password_hash, 1, "activo"],
        )
        .map_err(|e| format!("Error creando usuario admin: {}", e))?;
    } else {
        let password_actual: String = conn
            .query_row(
                "SELECT COALESCE(password_hash, '') FROM usuarios WHERE usuario = 'admin' LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap_or_default();

        if password_actual.trim().is_empty() {
            let password_hash = hash_password("admin")?;

            conn.execute(
                "
                UPDATE usuarios
                SET password_hash = ?1,
                    rol_id = 1,
                    estado = 'activo',
                    fecha_actualizacion = CURRENT_TIMESTAMP
                WHERE usuario = 'admin'
                ",
                params![password_hash],
            )
            .map_err(|e| format!("Error actualizando admin: {}", e))?;
        }
    }

    limpiar_permisos_duplicados(conn)?;
    crear_indice_unico_permisos(conn)?;

    Ok(())
}

fn registrar_log(
    conn: &Connection,
    usuario_id: Option<i64>,
    accion: &str,
    modulo: &str,
    descripcion: &str,
) -> Result<(), String> {
    conn.execute(
        "
        INSERT INTO logs (usuario_id, accion, modulo, descripcion)
        VALUES (?1, ?2, ?3, ?4)
        ",
        params![usuario_id, accion, modulo, descripcion],
    )
    .map_err(|e| format!("Error registrando log: {}", e))?;

    Ok(())
}

#[tauri::command]
pub fn obtener_usuario_actual(app: AppHandle) -> Result<UsuarioActual, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_usuarios_roles_permisos_logs(&conn)?;

    let usuario = conn
        .query_row(
            "
            SELECT u.id, u.nombre, u.usuario, u.rol_id, r.nombre
            FROM usuarios u
            INNER JOIN roles r ON r.id = u.rol_id
            WHERE u.estado = 'activo'
            ORDER BY u.id ASC
            LIMIT 1
            ",
            [],
            |row| {
                Ok(UsuarioActual {
                    id: row.get(0)?,
                    nombre: row.get(1)?,
                    usuario: row.get(2)?,
                    rol_id: row.get(3)?,
                    rol: row.get(4)?,
                })
            },
        )
        .map_err(|e| format!("Error obteniendo usuario actual: {}", e))?;

    Ok(usuario)
}

#[tauri::command]
pub fn login_usuario(app: AppHandle, datos: LoginPayload) -> Result<UsuarioActual, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_usuarios_roles_permisos_logs(&conn)?;

    let usuario_login = datos.usuario.trim();
    let password_login = datos.password.trim();

    if usuario_login.is_empty() || password_login.is_empty() {
        return Err("Debe ingresar usuario y contraseña.".to_string());
    }

    let resultado = conn.query_row(
        "
        SELECT
            u.id,
            u.nombre,
            u.usuario,
            u.password_hash,
            u.rol_id,
            r.nombre,
            u.estado,
            u.fecha_expiracion
        FROM usuarios u
        INNER JOIN roles r ON r.id = u.rol_id
        WHERE u.usuario = ?1
        LIMIT 1
        ",
        params![usuario_login],
        |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, Option<String>>(7)?,
            ))
        },
    );

    let (id, nombre, usuario, password_hash, rol_id, rol, estado, fecha_expiracion) =
        match resultado {
            Ok(data) => data,
            Err(_) => return Err("Usuario o contraseña incorrectos.".to_string()),
        };

    if estado != "activo" {
        return Err("Este usuario está desactivado.".to_string());
    }

    if let Some(fecha) = fecha_expiracion {
        if !fecha.trim().is_empty() {
            let expirado: i64 = conn
                .query_row(
                    "SELECT CASE WHEN date(?1) < date('now') THEN 1 ELSE 0 END",
                    params![fecha],
                    |row| row.get(0),
                )
                .map_err(|e| format!("Error validando expiración: {}", e))?;

            if expirado == 1 {
                return Err("El acceso de este usuario ha expirado.".to_string());
            }
        }
    }

    if !verificar_password(password_login, &password_hash)? {
        return Err("Usuario o contraseña incorrectos.".to_string());
    }

    conn.execute(
        "
        UPDATE usuarios
        SET ultimo_acceso = CURRENT_TIMESTAMP,
            fecha_actualizacion = CURRENT_TIMESTAMP
        WHERE id = ?1
        ",
        params![id],
    )
    .map_err(|e| format!("Error actualizando último acceso: {}", e))?;

    registrar_log(
        &conn,
        Some(id),
        "Inicio de sesión",
        "usuarios",
        &format!("El usuario {} inició sesión.", usuario),
    )?;

    Ok(UsuarioActual {
        id,
        nombre,
        usuario,
        rol_id,
        rol,
    })
}

#[tauri::command]
pub fn listar_roles(app: AppHandle) -> Result<Vec<Rol>, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_usuarios_roles_permisos_logs(&conn)?;

    let mut stmt = conn
        .prepare(
            "
            SELECT id, nombre, descripcion
            FROM roles
            ORDER BY id ASC
            ",
        )
        .map_err(|e| format!("Error preparando roles: {}", e))?;

    let roles = stmt
        .query_map([], |row| {
            Ok(Rol {
                id: row.get(0)?,
                nombre: row.get(1)?,
                descripcion: row.get(2)?,
            })
        })
        .map_err(|e| format!("Error consultando roles: {}", e))?
        .collect::<Result<Vec<Rol>, _>>()
        .map_err(|e| format!("Error leyendo roles: {}", e))?;

    Ok(roles)
}

#[tauri::command]
pub fn listar_usuarios(app: AppHandle) -> Result<Vec<Usuario>, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_usuarios_roles_permisos_logs(&conn)?;

    let mut stmt = conn
        .prepare(
            "
            SELECT
                u.id,
                u.nombre,
                u.usuario,
                u.rol_id,
                r.nombre,
                u.estado,
                u.ultimo_acceso,
                COALESCE(u.fecha_creacion, ''),
                u.correo,
                u.telefono,
                u.documento,
                u.cargo,
                u.observaciones,
                u.fecha_expiracion
            FROM usuarios u
            INNER JOIN roles r ON r.id = u.rol_id
            ORDER BY u.id DESC
            ",
        )
        .map_err(|e| format!("Error preparando usuarios: {}", e))?;

    let usuarios = stmt
        .query_map([], |row| {
            Ok(Usuario {
                id: row.get(0)?,
                nombre: row.get(1)?,
                usuario: row.get(2)?,
                rol_id: row.get(3)?,
                rol: row.get(4)?,
                estado: row.get(5)?,
                ultimo_acceso: row.get(6)?,
                fecha_creacion: row.get(7)?,
                correo: row.get(8)?,
                telefono: row.get(9)?,
                documento: row.get(10)?,
                cargo: row.get(11)?,
                observaciones: row.get(12)?,
                fecha_expiracion: row.get(13)?,
            })
        })
        .map_err(|e| format!("Error consultando usuarios: {}", e))?
        .collect::<Result<Vec<Usuario>, _>>()
        .map_err(|e| format!("Error leyendo usuarios: {}", e))?;

    Ok(usuarios)
}

#[tauri::command]
pub fn guardar_usuario(app: AppHandle, usuario: UsuarioPayload) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_usuarios_roles_permisos_logs(&conn)?;

    let nombre = usuario.nombre.trim();
    let nombre_usuario = usuario.usuario.trim();
    let estado = usuario.estado.unwrap_or_else(|| "activo".to_string());

    let correo = usuario.correo.unwrap_or_default().trim().to_string();
    let telefono = usuario.telefono.unwrap_or_default().trim().to_string();
    let documento = usuario.documento.unwrap_or_default().trim().to_string();
    let cargo = usuario.cargo.unwrap_or_default().trim().to_string();
    let observaciones = usuario.observaciones.unwrap_or_default().trim().to_string();
    let fecha_expiracion = usuario.fecha_expiracion.unwrap_or_default().trim().to_string();

    if nombre.is_empty() {
        return Err("El nombre es obligatorio.".to_string());
    }

    if nombre_usuario.is_empty() {
        return Err("El usuario de acceso es obligatorio.".to_string());
    }

    if usuario.rol_id <= 0 {
        return Err("Debe seleccionar un rol.".to_string());
    }

    if let Some(id) = usuario.id {
        let password_limpio = usuario.password.unwrap_or_default();

        if password_limpio.trim().is_empty() {
            conn.execute(
                "
                UPDATE usuarios
                SET nombre = ?1,
                    usuario = ?2,
                    rol_id = ?3,
                    estado = ?4,
                    correo = NULLIF(?5, ''),
                    telefono = NULLIF(?6, ''),
                    documento = NULLIF(?7, ''),
                    cargo = NULLIF(?8, ''),
                    observaciones = NULLIF(?9, ''),
                    fecha_expiracion = NULLIF(?10, ''),
                    fecha_actualizacion = CURRENT_TIMESTAMP
                WHERE id = ?11
                ",
                params![
                    nombre,
                    nombre_usuario,
                    usuario.rol_id,
                    estado,
                    correo,
                    telefono,
                    documento,
                    cargo,
                    observaciones,
                    fecha_expiracion,
                    id
                ],
            )
            .map_err(|e| {
                if e.to_string().contains("UNIQUE") {
                    "Ya existe otro usuario con ese nombre de acceso.".to_string()
                } else {
                    format!("Error actualizando usuario: {}", e)
                }
            })?;
        } else {
            let password_hash = hash_password(password_limpio.trim())?;

            conn.execute(
                "
                UPDATE usuarios
                SET nombre = ?1,
                    usuario = ?2,
                    password_hash = ?3,
                    rol_id = ?4,
                    estado = ?5,
                    correo = NULLIF(?6, ''),
                    telefono = NULLIF(?7, ''),
                    documento = NULLIF(?8, ''),
                    cargo = NULLIF(?9, ''),
                    observaciones = NULLIF(?10, ''),
                    fecha_expiracion = NULLIF(?11, ''),
                    fecha_actualizacion = CURRENT_TIMESTAMP
                WHERE id = ?12
                ",
                params![
                    nombre,
                    nombre_usuario,
                    password_hash,
                    usuario.rol_id,
                    estado,
                    correo,
                    telefono,
                    documento,
                    cargo,
                    observaciones,
                    fecha_expiracion,
                    id
                ],
            )
            .map_err(|e| {
                if e.to_string().contains("UNIQUE") {
                    "Ya existe otro usuario con ese nombre de acceso.".to_string()
                } else {
                    format!("Error actualizando usuario: {}", e)
                }
            })?;
        }

        registrar_log(
            &conn,
            Some(1),
            "Actualizar usuario",
            "usuarios",
            &format!("Se actualizó el usuario {}.", nombre_usuario),
        )?;

        Ok("Usuario actualizado correctamente.".to_string())
    } else {
        let password_limpio = usuario.password.unwrap_or_default();

        if password_limpio.trim().is_empty() {
            return Err("La contraseña es obligatoria para crear un usuario.".to_string());
        }

        let password_hash = hash_password(password_limpio.trim())?;

        conn.execute(
            "
            INSERT INTO usuarios (
                nombre,
                usuario,
                password_hash,
                rol_id,
                estado,
                correo,
                telefono,
                documento,
                cargo,
                observaciones,
                fecha_expiracion,
                fecha_creacion,
                fecha_actualizacion
            ) VALUES (
                ?1,
                ?2,
                ?3,
                ?4,
                ?5,
                NULLIF(?6, ''),
                NULLIF(?7, ''),
                NULLIF(?8, ''),
                NULLIF(?9, ''),
                NULLIF(?10, ''),
                NULLIF(?11, ''),
                CURRENT_TIMESTAMP,
                CURRENT_TIMESTAMP
            )
            ",
            params![
                nombre,
                nombre_usuario,
                password_hash,
                usuario.rol_id,
                estado,
                correo,
                telefono,
                documento,
                cargo,
                observaciones,
                fecha_expiracion
            ],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                "Ya existe un usuario con ese nombre de acceso.".to_string()
            } else {
                format!("Error creando usuario: {}", e)
            }
        })?;

        registrar_log(
            &conn,
            Some(1),
            "Crear usuario",
            "usuarios",
            &format!("Se creó el usuario {}.", nombre_usuario),
        )?;

        Ok("Usuario creado correctamente.".to_string())
    }
}

#[tauri::command]
pub fn desactivar_usuario(app: AppHandle, id: i64) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_usuarios_roles_permisos_logs(&conn)?;

    if id == 1 {
        return Err("No se puede desactivar el usuario administrador principal.".to_string());
    }

    conn.execute(
        "
        UPDATE usuarios
        SET estado = 'inactivo',
            fecha_actualizacion = CURRENT_TIMESTAMP
        WHERE id = ?1
        ",
        params![id],
    )
    .map_err(|e| format!("Error desactivando usuario: {}", e))?;

    registrar_log(
        &conn,
        Some(1),
        "Desactivar usuario",
        "usuarios",
        &format!("Se desactivó el usuario con ID {}.", id),
    )?;

    Ok("Usuario desactivado correctamente.".to_string())
}

#[tauri::command]
pub fn listar_permisos_rol(app: AppHandle, rol_id: i64) -> Result<Vec<Permiso>, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_usuarios_roles_permisos_logs(&conn)?;

    limpiar_permisos_duplicados(&conn)?;
    crear_indice_unico_permisos(&conn)?;

    let mut stmt = conn
        .prepare(
            "
            SELECT
                MIN(id) AS id,
                rol_id,
                modulo,
                MAX(puede_ver) AS puede_ver,
                MAX(puede_crear) AS puede_crear,
                MAX(puede_editar) AS puede_editar,
                MAX(puede_eliminar) AS puede_eliminar
            FROM permisos
            WHERE rol_id = ?1
            GROUP BY rol_id, modulo
            ORDER BY
                CASE modulo
                    WHEN 'dashboard' THEN 1
                    WHEN 'pos' THEN 2
                    WHEN 'productos' THEN 3
                    WHEN 'inventario' THEN 4
                    WHEN 'caja' THEN 5
                    WHEN 'reportes' THEN 6
                    WHEN 'usuarios' THEN 7
                    WHEN 'configuracion' THEN 8
                    ELSE 99
                END
            ",
        )
        .map_err(|e| format!("Error preparando permisos: {}", e))?;

    let permisos = stmt
        .query_map(params![rol_id], |row| {
            Ok(Permiso {
                id: row.get(0)?,
                rol_id: row.get(1)?,
                modulo: row.get(2)?,
                puede_ver: row.get(3)?,
                puede_crear: row.get(4)?,
                puede_editar: row.get(5)?,
                puede_eliminar: row.get(6)?,
            })
        })
        .map_err(|e| format!("Error consultando permisos: {}", e))?
        .collect::<Result<Vec<Permiso>, _>>()
        .map_err(|e| format!("Error leyendo permisos: {}", e))?;

    Ok(permisos)
}

#[tauri::command]
pub fn guardar_permisos_rol(app: AppHandle, permisos: Vec<Permiso>) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_usuarios_roles_permisos_logs(&conn)?;

    limpiar_permisos_duplicados(&conn)?;
    crear_indice_unico_permisos(&conn)?;

    for permiso in permisos {
        conn.execute(
            "
            INSERT INTO permisos (
                rol_id,
                modulo,
                puede_ver,
                puede_crear,
                puede_editar,
                puede_eliminar
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(rol_id, modulo) DO UPDATE SET
                puede_ver = excluded.puede_ver,
                puede_crear = excluded.puede_crear,
                puede_editar = excluded.puede_editar,
                puede_eliminar = excluded.puede_eliminar
            ",
            params![
                permiso.rol_id,
                permiso.modulo,
                permiso.puede_ver,
                permiso.puede_crear,
                permiso.puede_editar,
                permiso.puede_eliminar
            ],
        )
        .map_err(|e| format!("Error guardando permiso: {}", e))?;
    }

    limpiar_permisos_duplicados(&conn)?;
    crear_indice_unico_permisos(&conn)?;

    registrar_log(
        &conn,
        Some(1),
        "Actualizar accesos",
        "usuarios",
        "Se actualizaron los accesos de un rol.",
    )?;

    Ok("Accesos actualizados correctamente.".to_string())
}


// =========================================================
// CATEGORÍAS
// =========================================================

#[derive(Debug, Serialize)]
pub struct Categoria {
    pub id: i64,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub estado: String,
}

#[derive(Debug, Deserialize)]
pub struct NuevaCategoria {
    pub nombre: String,
    pub descripcion: Option<String>,
}

#[tauri::command]
pub fn listar_categorias(app: AppHandle) -> Result<Vec<Categoria>, String> {
    let conn = get_connection(&app)?;

    let mut stmt = conn
        .prepare("SELECT id, nombre, descripcion, estado FROM categorias ORDER BY id DESC")
        .map_err(|e| format!("Error preparando consulta: {}", e))?;

    let rows = stmt
        .query_map([], |row| {
            Ok(Categoria {
                id: row.get(0)?,
                nombre: row.get(1)?,
                descripcion: row.get(2)?,
                estado: row.get(3)?,
            })
        })
        .map_err(|e| format!("Error consultando categorías: {}", e))?;

    let mut categorias = Vec::new();

    for row in rows {
        categorias.push(row.map_err(|e| format!("Error leyendo categoría: {}", e))?);
    }

    Ok(categorias)
}

#[tauri::command]
pub fn crear_categoria(app: AppHandle, categoria: NuevaCategoria) -> Result<String, String> {
    let conn = get_connection(&app)?;

    if categoria.nombre.trim().is_empty() {
        return Err("El nombre de la categoría es obligatorio".to_string());
    }

    conn.execute(
        "INSERT INTO categorias (nombre, descripcion, estado) VALUES (?1, ?2, 'activo')",
        params![categoria.nombre.trim(), categoria.descripcion],
    )
    .map_err(|e| format!("Error creando categoría: {}", e))?;

    Ok("Categoría creada correctamente".to_string())
}

#[tauri::command]
pub fn actualizar_categoria(
    app: AppHandle,
    id: i64,
    nombre: String,
    descripcion: Option<String>,
) -> Result<String, String> {
    let conn = get_connection(&app)?;

    if nombre.trim().is_empty() {
        return Err("El nombre de la categoría es obligatorio".to_string());
    }

    conn.execute(
        "UPDATE categorias SET nombre = ?1, descripcion = ?2 WHERE id = ?3",
        params![nombre.trim(), descripcion, id],
    )
    .map_err(|e| format!("Error actualizando categoría: {}", e))?;

    Ok("Categoría actualizada correctamente".to_string())
}

#[tauri::command]
pub fn desactivar_categoria(app: AppHandle, id: i64) -> Result<String, String> {
    let conn = get_connection(&app)?;

    conn.execute(
        "UPDATE categorias SET estado = 'inactivo' WHERE id = ?1",
        params![id],
    )
    .map_err(|e| format!("Error desactivando categoría: {}", e))?;

    Ok("Categoría desactivada correctamente".to_string())
}

// =========================================================
// UNIDADES
// =========================================================

#[derive(Debug, Serialize)]
pub struct Unidad {
    pub id: i64,
    pub nombre: String,
    pub abreviatura: String,
    pub tipo: String,
    pub estado: String,
}

#[derive(Debug, Deserialize)]
pub struct NuevaUnidad {
    pub nombre: String,
    pub abreviatura: String,
    pub tipo: String,
}

#[tauri::command]
pub fn listar_unidades(app: AppHandle) -> Result<Vec<Unidad>, String> {
    let conn = get_connection(&app)?;

    let mut stmt = conn
        .prepare("SELECT id, nombre, abreviatura, tipo, estado FROM unidades ORDER BY id ASC")
        .map_err(|e| format!("Error preparando consulta: {}", e))?;

    let rows = stmt
        .query_map([], |row| {
            Ok(Unidad {
                id: row.get(0)?,
                nombre: row.get(1)?,
                abreviatura: row.get(2)?,
                tipo: row.get(3)?,
                estado: row.get(4)?,
            })
        })
        .map_err(|e| format!("Error consultando unidades: {}", e))?;

    let mut unidades = Vec::new();

    for row in rows {
        unidades.push(row.map_err(|e| format!("Error leyendo unidad: {}", e))?);
    }

    Ok(unidades)
}

#[tauri::command]
pub fn crear_unidad(app: AppHandle, unidad: NuevaUnidad) -> Result<String, String> {
    let conn = get_connection(&app)?;

    if unidad.nombre.trim().is_empty() || unidad.abreviatura.trim().is_empty() {
        return Err("El nombre y abreviatura son obligatorios".to_string());
    }

    conn.execute(
        "INSERT INTO unidades (nombre, abreviatura, tipo, estado) VALUES (?1, ?2, ?3, 'activo')",
        params![unidad.nombre.trim(), unidad.abreviatura.trim(), unidad.tipo.trim()],
    )
    .map_err(|e| format!("Error creando unidad: {}", e))?;

    Ok("Unidad creada correctamente".to_string())
}

// =========================================================
// PRODUCTOS
// =========================================================

#[derive(Debug, Serialize)]
pub struct Producto {
    pub id: i64,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub codigo_barras: Option<String>,
    pub categoria_id: Option<i64>,
    pub unidad_id: i64,
    pub precio_compra: f64,
    pub precio_venta: f64,
    pub stock_actual: f64,
    pub stock_minimo: f64,
    pub imagen: Option<String>,
    pub tipo_producto: String,
    pub controla_stock: i64,
    pub estado: String,
}

#[derive(Debug, Deserialize)]
pub struct NuevoProducto {
    pub nombre: String,
    pub descripcion: Option<String>,
    pub codigo_barras: Option<String>,
    pub categoria_id: Option<i64>,
    pub unidad_id: i64,
    pub precio_compra: f64,
    pub precio_venta: f64,
    pub stock_actual: f64,
    pub stock_minimo: f64,
    pub imagen: Option<String>,
    pub tipo_producto: String,
    pub controla_stock: i64,
}

#[tauri::command]
pub fn listar_productos(app: AppHandle) -> Result<Vec<Producto>, String> {
    let conn = get_connection(&app)?;

    let mut stmt = conn
        .prepare(
            "SELECT id, nombre, descripcion, codigo_barras, categoria_id, unidad_id,
                    precio_compra, precio_venta, stock_actual, stock_minimo, imagen,
                    tipo_producto, controla_stock, estado
             FROM productos
             ORDER BY id DESC",
        )
        .map_err(|e| format!("Error preparando consulta: {}", e))?;

    let rows = stmt
        .query_map([], |row| {
            Ok(Producto {
                id: row.get(0)?,
                nombre: row.get(1)?,
                descripcion: row.get(2)?,
                codigo_barras: row.get(3)?,
                categoria_id: row.get(4)?,
                unidad_id: row.get(5)?,
                precio_compra: row.get(6)?,
                precio_venta: row.get(7)?,
                stock_actual: row.get(8)?,
                stock_minimo: row.get(9)?,
                imagen: row.get(10)?,
                tipo_producto: row.get(11)?,
                controla_stock: row.get(12)?,
                estado: row.get(13)?,
            })
        })
        .map_err(|e| format!("Error consultando productos: {}", e))?;

    let mut productos = Vec::new();

    for row in rows {
        productos.push(row.map_err(|e| format!("Error leyendo producto: {}", e))?);
    }

    Ok(productos)
}

#[tauri::command]
pub fn crear_producto(app: AppHandle, producto: NuevoProducto) -> Result<String, String> {
    let conn = get_connection(&app)?;

    if producto.nombre.trim().is_empty() {
        return Err("El nombre del producto es obligatorio".to_string());
    }

    conn.execute(
        "INSERT INTO productos (
            nombre, descripcion, codigo_barras, categoria_id, unidad_id,
            precio_compra, precio_venta, stock_actual, stock_minimo,
            imagen, tipo_producto, controla_stock, estado
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 'activo')",
        params![
            producto.nombre.trim(),
            producto.descripcion,
            producto.codigo_barras,
            producto.categoria_id,
            producto.unidad_id,
            producto.precio_compra,
            producto.precio_venta,
            producto.stock_actual,
            producto.stock_minimo,
            producto.imagen,
            producto.tipo_producto,
            producto.controla_stock
        ],
    )
    .map_err(|e| format!("Error creando producto: {}", e))?;

    Ok("Producto creado correctamente".to_string())
}

#[tauri::command]
pub fn desactivar_producto(app: AppHandle, id: i64) -> Result<String, String> {
    let conn = get_connection(&app)?;

    conn.execute(
        "UPDATE productos SET estado = 'inactivo' WHERE id = ?1",
        params![id],
    )
    .map_err(|e| format!("Error desactivando producto: {}", e))?;

    Ok("Producto desactivado correctamente".to_string())
}

// =========================================================
// PRODUCTOS COMPUESTOS / RECETAS
// =========================================================

#[derive(Debug, Serialize)]
pub struct RecetaItem {
    pub id: i64,
    pub producto_final_id: i64,
    pub insumo_id: i64,
    pub cantidad: f64,
    pub unidad_id: i64,
}

#[derive(Debug, Deserialize)]
pub struct NuevoRecetaItem {
    pub producto_final_id: i64,
    pub insumo_id: i64,
    pub cantidad: f64,
    pub unidad_id: i64,
}

#[tauri::command]
pub fn listar_receta_producto(
    app: AppHandle,
    producto_final_id: i64,
) -> Result<Vec<RecetaItem>, String> {
    let conn = get_connection(&app)?;

    let mut stmt = conn
        .prepare(
            "SELECT id, producto_final_id, insumo_id, cantidad, unidad_id
             FROM producto_recetas
             WHERE producto_final_id = ?1
             ORDER BY id ASC",
        )
        .map_err(|e| format!("Error preparando consulta: {}", e))?;

    let rows = stmt
        .query_map(params![producto_final_id], |row| {
            Ok(RecetaItem {
                id: row.get(0)?,
                producto_final_id: row.get(1)?,
                insumo_id: row.get(2)?,
                cantidad: row.get(3)?,
                unidad_id: row.get(4)?,
            })
        })
        .map_err(|e| format!("Error consultando receta: {}", e))?;

    let mut receta = Vec::new();

    for row in rows {
        receta.push(row.map_err(|e| format!("Error leyendo receta: {}", e))?);
    }

    Ok(receta)
}

#[tauri::command]
pub fn agregar_insumo_receta(app: AppHandle, item: NuevoRecetaItem) -> Result<String, String> {
    let conn = get_connection(&app)?;

    if item.cantidad <= 0.0 {
        return Err("La cantidad del insumo debe ser mayor a cero".to_string());
    }

    conn.execute(
        "INSERT INTO producto_recetas (producto_final_id, insumo_id, cantidad, unidad_id)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            item.producto_final_id,
            item.insumo_id,
            item.cantidad,
            item.unidad_id
        ],
    )
    .map_err(|e| format!("Error agregando insumo a receta: {}", e))?;

    Ok("Insumo agregado a la receta correctamente".to_string())
}

#[tauri::command]
pub fn eliminar_insumo_receta(app: AppHandle, id: i64) -> Result<String, String> {
    let conn = get_connection(&app)?;

    conn.execute("DELETE FROM producto_recetas WHERE id = ?1", params![id])
        .map_err(|e| format!("Error eliminando insumo de receta: {}", e))?;

    Ok("Insumo eliminado de la receta correctamente".to_string())
}

// =========================================================
// CLIENTES
// =========================================================

#[derive(Debug, Serialize)]
pub struct Cliente {
    pub id: i64,
    pub nombre: String,
    pub telefono: Option<String>,
    pub direccion: Option<String>,
    pub documento: Option<String>,
    pub correo: Option<String>,
    pub observaciones: Option<String>,
    pub estado: String,
}

#[derive(Debug, Deserialize)]
pub struct NuevoCliente {
    pub nombre: String,
    pub telefono: Option<String>,
    pub direccion: Option<String>,
    pub documento: Option<String>,
    pub correo: Option<String>,
    pub observaciones: Option<String>,
}

#[tauri::command]
pub fn listar_clientes(app: AppHandle) -> Result<Vec<Cliente>, String> {
    let conn = get_connection(&app)?;

    let mut stmt = conn
        .prepare(
            "SELECT id, nombre, telefono, direccion, documento, correo, observaciones, estado
             FROM clientes
             ORDER BY id DESC",
        )
        .map_err(|e| format!("Error preparando consulta: {}", e))?;

    let rows = stmt
        .query_map([], |row| {
            Ok(Cliente {
                id: row.get(0)?,
                nombre: row.get(1)?,
                telefono: row.get(2)?,
                direccion: row.get(3)?,
                documento: row.get(4)?,
                correo: row.get(5)?,
                observaciones: row.get(6)?,
                estado: row.get(7)?,
            })
        })
        .map_err(|e| format!("Error consultando clientes: {}", e))?;

    let mut clientes = Vec::new();

    for row in rows {
        clientes.push(row.map_err(|e| format!("Error leyendo cliente: {}", e))?);
    }

    Ok(clientes)
}

#[tauri::command]
pub fn crear_cliente(app: AppHandle, cliente: NuevoCliente) -> Result<String, String> {
    let conn = get_connection(&app)?;

    if cliente.nombre.trim().is_empty() {
        return Err("El nombre del cliente es obligatorio".to_string());
    }

    conn.execute(
        "INSERT INTO clientes (nombre, telefono, direccion, documento, correo, observaciones, estado)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'activo')",
        params![
            cliente.nombre.trim(),
            cliente.telefono,
            cliente.direccion,
            cliente.documento,
            cliente.correo,
            cliente.observaciones
        ],
    )
    .map_err(|e| format!("Error creando cliente: {}", e))?;

    Ok("Cliente creado correctamente".to_string())
}

// =========================================================
// PROVEEDORES
// =========================================================

#[derive(Debug, Serialize)]
pub struct Proveedor {
    pub id: i64,
    pub nombre: String,
    pub telefono: Option<String>,
    pub direccion: Option<String>,
    pub correo: Option<String>,
    pub observaciones: Option<String>,
    pub estado: String,
}

#[derive(Debug, Deserialize)]
pub struct NuevoProveedor {
    pub nombre: String,
    pub telefono: Option<String>,
    pub direccion: Option<String>,
    pub correo: Option<String>,
    pub observaciones: Option<String>,
}

#[tauri::command]
pub fn listar_proveedores(app: AppHandle) -> Result<Vec<Proveedor>, String> {
    let conn = get_connection(&app)?;

    let mut stmt = conn
        .prepare(
            "SELECT id, nombre, telefono, direccion, correo, observaciones, estado
             FROM proveedores
             ORDER BY id DESC",
        )
        .map_err(|e| format!("Error preparando consulta: {}", e))?;

    let rows = stmt
        .query_map([], |row| {
            Ok(Proveedor {
                id: row.get(0)?,
                nombre: row.get(1)?,
                telefono: row.get(2)?,
                direccion: row.get(3)?,
                correo: row.get(4)?,
                observaciones: row.get(5)?,
                estado: row.get(6)?,
            })
        })
        .map_err(|e| format!("Error consultando proveedores: {}", e))?;

    let mut proveedores = Vec::new();

    for row in rows {
        proveedores.push(row.map_err(|e| format!("Error leyendo proveedor: {}", e))?);
    }

    Ok(proveedores)
}

#[tauri::command]
pub fn crear_proveedor(app: AppHandle, proveedor: NuevoProveedor) -> Result<String, String> {
    let conn = get_connection(&app)?;

    if proveedor.nombre.trim().is_empty() {
        return Err("El nombre del proveedor es obligatorio".to_string());
    }

    conn.execute(
        "INSERT INTO proveedores (nombre, telefono, direccion, correo, observaciones, estado)
         VALUES (?1, ?2, ?3, ?4, ?5, 'activo')",
        params![
            proveedor.nombre.trim(),
            proveedor.telefono,
            proveedor.direccion,
            proveedor.correo,
            proveedor.observaciones
        ],
    )
    .map_err(|e| format!("Error creando proveedor: {}", e))?;

    Ok("Proveedor creado correctamente".to_string())
}

// =========================================================
// MÉTODOS DE PAGO
// =========================================================

#[derive(Debug, Serialize)]
pub struct MetodoPago {
    pub id: i64,
    pub nombre: String,
    pub estado: String,
}

#[tauri::command]
pub fn listar_metodos_pago(app: AppHandle) -> Result<Vec<MetodoPago>, String> {
    let conn = get_connection(&app)?;

    let mut stmt = conn
        .prepare("SELECT id, nombre, estado FROM metodos_pago ORDER BY id ASC")
        .map_err(|e| format!("Error preparando consulta: {}", e))?;

    let rows = stmt
        .query_map([], |row| {
            Ok(MetodoPago {
                id: row.get(0)?,
                nombre: row.get(1)?,
                estado: row.get(2)?,
            })
        })
        .map_err(|e| format!("Error consultando métodos de pago: {}", e))?;

    let mut metodos = Vec::new();

    for row in rows {
        metodos.push(row.map_err(|e| format!("Error leyendo método de pago: {}", e))?);
    }

    Ok(metodos)
}
// =========================================================
// CONFIGURACIÓN DEL NEGOCIO
// =========================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct ConfiguracionNegocio {
    pub id: Option<i64>,
    pub nombre_negocio: String,
    pub direccion: Option<String>,
    pub telefono: Option<String>,
    pub correo: Option<String>,
    pub logo: Option<String>,
    pub moneda: String,
    pub impuesto: f64,
    pub qr_activo: i64,
    pub color_principal: String,
    pub color_secundario: String,
    pub color_texto: String,
    pub color_menu_item: String,
    pub modo_tema: String,
}

#[tauri::command]
pub fn obtener_configuracion_negocio(app: AppHandle) -> Result<ConfiguracionNegocio, String> {
    let conn = get_connection(&app)?;

    conn.execute(
        "
        INSERT OR IGNORE INTO configuracion_negocio (
            id,
            nombre_negocio,
            direccion,
            telefono,
            correo,
            logo,
            moneda,
            impuesto,
            qr_activo,
            color_principal,
            color_secundario,
            color_texto,
            color_menu_item,
            modo_tema
        ) VALUES (
            1,
            'Mi Negocio',
            '',
            '',
            '',
            '',
            'Bs',
            0,
            1,
            '#0080ff',
            '#111827',
            '#ffffff',
            '#1e293b',
            'claro'
        )
        ",
        [],
    )
    .map_err(|e| format!("Error creando configuración inicial: {}", e))?;

    conn.query_row(
        "
        SELECT
            id,
            nombre_negocio,
            direccion,
            telefono,
            correo,
            logo,
            moneda,
            impuesto,
            qr_activo,
            color_principal,
            color_secundario,
            COALESCE(color_texto, '#ffffff') AS color_texto,
            COALESCE(color_menu_item, '#1e293b') AS color_menu_item,
            modo_tema
        FROM configuracion_negocio
        WHERE id = 1
        LIMIT 1
        ",
        [],
        |row| {
            Ok(ConfiguracionNegocio {
                id: row.get(0)?,
                nombre_negocio: row.get(1)?,
                direccion: row.get(2)?,
                telefono: row.get(3)?,
                correo: row.get(4)?,
                logo: row.get(5)?,
                moneda: row.get(6)?,
                impuesto: row.get(7)?,
                qr_activo: row.get(8)?,
                color_principal: row.get(9)?,
                color_secundario: row.get(10)?,
                color_texto: row.get(11)?,
                color_menu_item: row.get(12)?,
                modo_tema: row.get(13)?,
            })
        },
    )
    .map_err(|e| format!("Error obteniendo configuración: {}", e))
}

#[tauri::command]
pub fn guardar_configuracion_negocio(
    app: AppHandle,
    config: ConfiguracionNegocio,
) -> Result<String, String> {
    let conn = get_connection(&app)?;

    if config.nombre_negocio.trim().is_empty() {
        return Err("El nombre del negocio es obligatorio".to_string());
    }

    conn.execute(
        "
        INSERT INTO configuracion_negocio (
            id,
            nombre_negocio,
            direccion,
            telefono,
            correo,
            logo,
            moneda,
            impuesto,
            qr_activo,
            color_principal,
            color_secundario,
            color_texto,
            color_menu_item,
            modo_tema,
            fecha_actualizacion
        ) VALUES (
            1,
            ?1,
            ?2,
            ?3,
            ?4,
            ?5,
            ?6,
            ?7,
            ?8,
            ?9,
            ?10,
            ?11,
            ?12,
            ?13,
            CURRENT_TIMESTAMP
        )
        ON CONFLICT(id) DO UPDATE SET
            nombre_negocio = excluded.nombre_negocio,
            direccion = excluded.direccion,
            telefono = excluded.telefono,
            correo = excluded.correo,
            logo = excluded.logo,
            moneda = excluded.moneda,
            impuesto = excluded.impuesto,
            qr_activo = excluded.qr_activo,
            color_principal = excluded.color_principal,
            color_secundario = excluded.color_secundario,
            color_texto = excluded.color_texto,
            color_menu_item = excluded.color_menu_item,
            modo_tema = excluded.modo_tema,
            fecha_actualizacion = CURRENT_TIMESTAMP
        ",
        params![
            config.nombre_negocio.trim(),
            config.direccion,
            config.telefono,
            config.correo,
            config.logo,
            config.moneda,
            config.impuesto,
            config.qr_activo,
            config.color_principal,
            config.color_secundario,
            config.color_texto,
            config.color_menu_item,
            config.modo_tema,
        ],
    )
    .map_err(|e| format!("Error guardando configuración: {}", e))?;

    Ok("Configuración guardada correctamente.".to_string())
}

// =========================================================
// INVENTARIO BASE
// =========================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct InventarioItem {
    pub id: Option<i64>,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub codigo: Option<String>,
    pub categoria: Option<String>,
    pub unidad: String,
    pub costo_compra: f64,
    pub stock_actual: f64,
    pub stock_minimo: f64,
    pub imagen: Option<String>,
    pub estado: Option<String>,
}

#[tauri::command]
pub fn listar_inventario_items(app: AppHandle) -> Result<Vec<InventarioItem>, String> {
    let conn = get_connection(&app)?;

    let mut stmt = conn
        .prepare(
            "
            SELECT
                id,
                nombre,
                descripcion,
                codigo,
                categoria,
                unidad,
                costo_compra,
                stock_actual,
                stock_minimo,
                imagen,
                estado
            FROM inventario_items
            WHERE estado = 'activo'
            ORDER BY nombre ASC
            ",
        )
        .map_err(|e| format!("Error preparando consulta de inventario: {}", e))?;

    let rows = stmt
        .query_map([], |row| {
            Ok(InventarioItem {
                id: row.get(0)?,
                nombre: row.get(1)?,
                descripcion: row.get(2)?,
                codigo: row.get(3)?,
                categoria: row.get(4)?,
                unidad: row.get(5)?,
                costo_compra: row.get(6)?,
                stock_actual: row.get(7)?,
                stock_minimo: row.get(8)?,
                imagen: row.get(9)?,
                estado: row.get(10)?,
            })
        })
        .map_err(|e| format!("Error listando inventario: {}", e))?;

    let mut resultado = Vec::new();

    for row in rows {
        resultado.push(row.map_err(|e| format!("Error leyendo inventario: {}", e))?);
    }

    Ok(resultado)
}

#[tauri::command]
pub fn guardar_inventario_item(
    app: AppHandle,
    item: InventarioItem,
) -> Result<String, String> {
    let conn = get_connection(&app)?;

    if item.nombre.trim().is_empty() {
        return Err("El nombre del ítem es obligatorio.".to_string());
    }

    let unidad = if item.unidad.trim().is_empty() {
        "unidad".to_string()
    } else {
        item.unidad.trim().to_string()
    };

    match item.id {
        Some(id) => {
            conn.execute(
                "
                UPDATE inventario_items SET
                    nombre = ?1,
                    descripcion = ?2,
                    codigo = ?3,
                    categoria = ?4,
                    unidad = ?5,
                    costo_compra = ?6,
                    stock_actual = ?7,
                    stock_minimo = ?8,
                    imagen = ?9,
                    fecha_actualizacion = CURRENT_TIMESTAMP
                WHERE id = ?10
                ",
                params![
                    item.nombre.trim(),
                    item.descripcion,
                    item.codigo,
                    item.categoria,
                    unidad,
                    item.costo_compra,
                    item.stock_actual,
                    item.stock_minimo,
                    item.imagen,
                    id,
                ],
            )
            .map_err(|e| format!("Error actualizando ítem de inventario: {}", e))?;

            Ok("Ítem de inventario actualizado correctamente.".to_string())
        }
        None => {
            conn.execute(
                "
                INSERT INTO inventario_items (
                    nombre,
                    descripcion,
                    codigo,
                    categoria,
                    unidad,
                    costo_compra,
                    stock_actual,
                    stock_minimo,
                    imagen,
                    estado
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'activo'
                )
                ",
                params![
                    item.nombre.trim(),
                    item.descripcion,
                    item.codigo,
                    item.categoria,
                    unidad,
                    item.costo_compra,
                    item.stock_actual,
                    item.stock_minimo,
                    item.imagen,
                ],
            )
            .map_err(|e| format!("Error creando ítem de inventario: {}", e))?;

            Ok("Ítem de inventario creado correctamente.".to_string())
        }
    }
}

#[tauri::command]
pub fn desactivar_inventario_item(app: AppHandle, id: i64) -> Result<String, String> {
    let conn = get_connection(&app)?;

    conn.execute(
        "
        UPDATE inventario_items SET
            estado = 'inactivo',
            fecha_actualizacion = CURRENT_TIMESTAMP
        WHERE id = ?1
        ",
        params![id],
    )
    .map_err(|e| format!("Error desactivando ítem de inventario: {}", e))?;

    Ok("Ítem de inventario desactivado correctamente.".to_string())
}
#[tauri::command]
pub fn eliminar_usuario(app: AppHandle, id: i64) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_usuarios_roles_permisos_logs(&conn)?;

    if id == 1 {
        return Err("No se puede eliminar el usuario administrador principal.".to_string());
    }

    let historial: i64 = conn
        .query_row(
            "
            SELECT
                (SELECT COUNT(*) FROM ventas WHERE usuario_id = ?1) +
                (SELECT COUNT(*) FROM caja WHERE usuario_id = ?1) +
                (SELECT COUNT(*) FROM movimientos_caja WHERE usuario_id = ?1) +
                (SELECT COUNT(*) FROM inventario_movimientos WHERE usuario_id = ?1) +
                (SELECT COUNT(*) FROM compras WHERE usuario_id = ?1) +
                (SELECT COUNT(*) FROM logs WHERE usuario_id = ?1)
            ",
            params![id],
            |row| row.get(0),
        )
        .map_err(|e| format!("Error verificando historial del usuario: {}", e))?;

    if historial > 0 {
        return Err(
            "Este usuario tiene historial registrado. Por seguridad no se puede eliminar; desactívalo para conservar la auditoría."
                .to_string(),
        );
    }

    let filas = conn
        .execute("DELETE FROM usuarios WHERE id = ?1", params![id])
        .map_err(|e| format!("Error eliminando usuario: {}", e))?;

    if filas == 0 {
        return Err("No se encontró el usuario para eliminar.".to_string());
    }

    Ok("Usuario eliminado correctamente.".to_string())
}