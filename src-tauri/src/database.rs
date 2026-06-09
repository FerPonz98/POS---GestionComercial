use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use password_hash::SaltString;
use rand_core::OsRng;
use rusqlite::{params, Connection, OptionalExtension};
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

    fs::create_dir_all(&app_dir).map_err(|e| format!("Error creando carpeta de datos: {}", e))?;

    let db_path = app_dir.join("gestion_comercial.db");

    let conn = Connection::open(&db_path).map_err(|e| format!("Error abriendo base de datos: {}", e))?;

    // Migración temprana de inventario.
    // Esto evita errores cuando schema.sql intenta crear índices sobre columnas nuevas
    // en una base SQLite que ya existía antes de agregar esas columnas.
    asegurar_tabla_inventario_items(&conn)?;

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
    asegurar_tablas_catalogos(&conn)?;
    asegurar_tablas_productos_venta(&conn)?;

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

    asegurar_tabla_inventario_items(&conn)?;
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
    let parsed_hash = PasswordHash::new(password_hash).map_err(|e| format!("Hash inválido: {}", e))?;

    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok())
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

    let (id, nombre, usuario, password_hash, rol_id, rol, estado, fecha_expiracion) = match resultado {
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
        .unwrap_or(0);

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

fn redondear_2(valor: f64) -> f64 {
    (valor * 100.0).round() / 100.0
}

fn limpiar_texto_opcional(valor: Option<String>) -> Option<String> {
    let limpio = valor.unwrap_or_default().trim().to_string();

    if limpio.is_empty() {
        None
    } else {
        Some(limpio)
    }
}

fn es_unidad_de_presentacion(valor: &str) -> bool {
    matches!(
        valor.trim().to_lowercase().as_str(),
        "bolsa"
            | "caja"
            | "paquete"
            | "paq"
            | "botella"
            | "bot"
            | "bidon"
            | "bidón"
            | "porcion"
            | "porción"
            | "porc"
    )
}

fn limpiar_unidad_contenido(valor: String) -> String {
    let limpio = valor.trim().to_string();

    if limpio.is_empty() {
        return "kg".to_string();
    }

    if es_unidad_de_presentacion(&limpio) {
        return "kg".to_string();
    }

    limpio
}


fn asegurar_tabla_inventario_items(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS inventario_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nombre TEXT NOT NULL,
            descripcion TEXT,
            codigo TEXT,
            categoria TEXT,

            -- Presentación base del producto: bolsa, botella, caja, bidón, unidad, etc.
            unidad TEXT NOT NULL DEFAULT 'unidad',
            unidad_compra TEXT NOT NULL DEFAULT 'unidad',

            -- Contenido por presentación: 1 kg, 500 ml, 30 unidades, etc.
            contenido_por_unidad REAL NOT NULL DEFAULT 1,
            unidad_contenido TEXT NOT NULL DEFAULT 'unidad',
            unidad_principal TEXT NOT NULL DEFAULT 'unidad',

            -- Campos mantenidos por compatibilidad con versiones anteriores.
            cantidad_compra REAL NOT NULL DEFAULT 0,
            modo_presentacion TEXT NOT NULL DEFAULT 'contenido',
            costo_compra REAL NOT NULL DEFAULT 0,

            -- Stock en presentaciones.
            -- Ejemplo: 10 bolsas, 5 botellas, 3 cajas.
            stock_actual REAL NOT NULL DEFAULT 0,
            stock_minimo REAL NOT NULL DEFAULT 0,

            imagen TEXT,
            estado TEXT NOT NULL DEFAULT 'activo',
            fecha_creacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            fecha_actualizacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS inventario_compras (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            inventario_item_id INTEGER NOT NULL,

            -- Cantidad comprada en presentaciones.
            -- Ejemplo: 10 bolsas, 12 botellas, 3 cajas.
            cantidad_compra REAL NOT NULL DEFAULT 0,
            unidad_compra TEXT NOT NULL DEFAULT 'unidad',

            -- Contenido de cada presentación al momento de registrar la compra.
            contenido_por_unidad REAL NOT NULL DEFAULT 1,
            unidad_contenido TEXT NOT NULL DEFAULT 'unidad',

            costo_compra REAL NOT NULL DEFAULT 0,

            -- Stock agregado en presentaciones.
            -- Ejemplo: compré 10 bolsas => stock_agregado = 10.
            stock_agregado REAL NOT NULL DEFAULT 0,

            fecha_compra TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            observacion TEXT,
            estado TEXT NOT NULL DEFAULT 'activo',
            fecha_creacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,

            FOREIGN KEY (inventario_item_id) REFERENCES inventario_items(id)
        );

        CREATE INDEX IF NOT EXISTS idx_inventario_items_nombre
        ON inventario_items(nombre);

        CREATE INDEX IF NOT EXISTS idx_inventario_items_codigo
        ON inventario_items(codigo);

        CREATE INDEX IF NOT EXISTS idx_inventario_items_estado
        ON inventario_items(estado);

        CREATE INDEX IF NOT EXISTS idx_inventario_compras_item
        ON inventario_compras(inventario_item_id);

        CREATE INDEX IF NOT EXISTS idx_inventario_compras_fecha
        ON inventario_compras(fecha_compra);
        ",
    )
    .map_err(|e| format!("Error creando tablas de inventario: {}", e))?;

    if !columna_existe(conn, "inventario_items", "codigo_barras")? {
        conn.execute("ALTER TABLE inventario_items ADD COLUMN codigo_barras TEXT", [])
            .map_err(|e| format!("Error agregando codigo_barras: {}", e))?;
    }

    if !columna_existe(conn, "inventario_items", "cantidad_compra")? {
        conn.execute(
            "ALTER TABLE inventario_items ADD COLUMN cantidad_compra REAL NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| format!("Error agregando cantidad_compra: {}", e))?;
    }

    if !columna_existe(conn, "inventario_items", "unidad_compra")? {
        conn.execute(
            "ALTER TABLE inventario_items ADD COLUMN unidad_compra TEXT NOT NULL DEFAULT 'unidad'",
            [],
        )
        .map_err(|e| format!("Error agregando unidad_compra: {}", e))?;
    }

    if !columna_existe(conn, "inventario_items", "contenido_por_unidad")? {
        conn.execute(
            "ALTER TABLE inventario_items ADD COLUMN contenido_por_unidad REAL NOT NULL DEFAULT 1",
            [],
        )
        .map_err(|e| format!("Error agregando contenido_por_unidad: {}", e))?;
    }

    if !columna_existe(conn, "inventario_items", "unidad_contenido")? {
        conn.execute(
            "ALTER TABLE inventario_items ADD COLUMN unidad_contenido TEXT NOT NULL DEFAULT 'unidad'",
            [],
        )
        .map_err(|e| format!("Error agregando unidad_contenido: {}", e))?;
    }

    if !columna_existe(conn, "inventario_items", "unidad_principal")? {
        conn.execute(
            "ALTER TABLE inventario_items ADD COLUMN unidad_principal TEXT NOT NULL DEFAULT 'unidad'",
            [],
        )
        .map_err(|e| format!("Error agregando unidad_principal: {}", e))?;
    }

    if !columna_existe(conn, "inventario_items", "modo_presentacion")? {
        conn.execute(
            "ALTER TABLE inventario_items ADD COLUMN modo_presentacion TEXT NOT NULL DEFAULT 'contenido'",
            [],
        )
        .map_err(|e| format!("Error agregando modo_presentacion: {}", e))?;
    }

    conn.execute(
        "
        CREATE INDEX IF NOT EXISTS idx_inventario_items_codigo_barras
        ON inventario_items(codigo_barras)
        ",
        [],
    )
    .map_err(|e| format!("Error creando índice codigo_barras: {}", e))?;

    Ok(())
}

#[derive(Debug, Serialize, Deserialize)]
pub struct InventarioItem {
    pub id: Option<i64>,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub codigo: Option<String>,
    pub codigo_barras: Option<String>,
    pub categoria: Option<String>,

    // Presentación del producto: bolsa, botella, caja, bidón, unidad, paquete.
    pub unidad: String,
    pub unidad_compra: Option<String>,

    // Contenido de cada presentación: 1 kg, 500 ml, 30 unidades.
    pub contenido_por_unidad: Option<f64>,
    pub unidad_contenido: Option<String>,
    pub unidad_principal: Option<String>,

    // Stock guardado en presentaciones.
    pub stock_actual: f64,
    pub stock_minimo: f64,

    pub imagen: Option<String>,
    pub estado: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct InventarioCompra {
    pub id: Option<i64>,
    pub inventario_item_id: i64,
    pub cantidad_compra: f64,
    pub unidad_compra: String,
    pub contenido_por_unidad: f64,
    pub unidad_contenido: String,
    pub costo_compra: f64,
    pub stock_agregado: f64,
    pub fecha_compra: String,
    pub observacion: Option<String>,
    pub estado: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct NuevaCompraInventario {
    pub id: Option<i64>,
    pub inventario_item_id: i64,
    pub cantidad_compra: f64,
    pub unidad_compra: String,
    pub contenido_por_unidad: f64,
    pub unidad_contenido: String,
    pub costo_compra: f64,
    pub stock_agregado: f64,
    pub fecha_compra: String,
    pub observacion: Option<String>,
}

#[tauri::command]
pub fn listar_inventario_items(app: AppHandle) -> Result<Vec<InventarioItem>, String> {
    let conn = get_connection(&app)?;
    asegurar_tabla_inventario_items(&conn)?;

    let mut stmt = conn
        .prepare(
            "
            SELECT
                id,
                nombre,
                descripcion,
                codigo,
                codigo_barras,
                categoria,
                COALESCE(unidad, 'unidad'),
                COALESCE(unidad_compra, unidad, 'unidad'),
                COALESCE(contenido_por_unidad, 1),
                COALESCE(unidad_contenido, unidad_principal, 'unidad'),
                COALESCE(unidad_principal, unidad_contenido, 'unidad'),
                COALESCE(stock_actual, 0),
                COALESCE(stock_minimo, 0),
                imagen,
                COALESCE(estado, 'activo')
            FROM inventario_items
            WHERE COALESCE(estado, 'activo') = 'activo'
            ORDER BY nombre COLLATE NOCASE ASC
            ",
        )
        .map_err(|e| format!("Error preparando consulta de inventario: {}", e))?;

    let rows = stmt
        .query_map([], |row| {
            Ok(InventarioItem {
                id: Some(row.get::<_, i64>(0)?),
                nombre: row.get(1)?,
                descripcion: row.get(2)?,
                codigo: row.get(3)?,
                codigo_barras: row.get(4)?,
                categoria: row.get(5)?,
                unidad: row.get(6)?,
                unidad_compra: row.get(7)?,
                contenido_por_unidad: row.get(8)?,
                unidad_contenido: row.get(9)?,
                unidad_principal: row.get(10)?,
                stock_actual: row.get(11)?,
                stock_minimo: row.get(12)?,
                imagen: row.get(13)?,
                estado: Some(row.get(14)?),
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
pub fn guardar_inventario_item(app: AppHandle, item: InventarioItem) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tabla_inventario_items(&conn)?;

    let nombre = item.nombre.trim().to_string();

    if nombre.is_empty() {
        return Err("El nombre del producto es obligatorio.".to_string());
    }

    let descripcion = limpiar_texto_opcional(item.descripcion);
    let codigo = limpiar_texto_opcional(item.codigo);
    let codigo_barras = limpiar_texto_opcional(item.codigo_barras);
    let categoria = limpiar_texto_opcional(item.categoria);

    let unidad_compra = item
        .unidad_compra
        .unwrap_or_else(|| item.unidad.clone())
        .trim()
        .to_string();

    let unidad_compra = if unidad_compra.is_empty() {
        "unidad".to_string()
    } else {
        unidad_compra
    };

    let contenido_por_unidad = redondear_2(item.contenido_por_unidad.unwrap_or(1.0));

    if contenido_por_unidad <= 0.0 {
        return Err("El contenido por presentación debe ser mayor a cero.".to_string());
    }

    let unidad_contenido = limpiar_unidad_contenido(
        item.unidad_contenido
            .or(item.unidad_principal)
            .unwrap_or_else(|| "kg".to_string()),
    );

    // Stock guardado en presentaciones.
    // Ejemplo: 10 bolsas, no 10 kg.
    let stock_actual = redondear_2(item.stock_actual);
    let stock_minimo = redondear_2(item.stock_minimo);

    match item.id {
        Some(id) => {
            conn.execute(
                "
                UPDATE inventario_items
                SET nombre = ?1,
                    descripcion = ?2,
                    codigo = ?3,
                    codigo_barras = ?4,
                    categoria = ?5,
                    unidad = ?6,
                    unidad_compra = ?6,
                    contenido_por_unidad = ?7,
                    unidad_contenido = ?8,
                    unidad_principal = ?8,
                    stock_actual = ?9,
                    stock_minimo = ?10,
                    imagen = ?11,
                    estado = 'activo',
                    fecha_actualizacion = CURRENT_TIMESTAMP
                WHERE id = ?12
                ",
                params![
                    nombre,
                    descripcion,
                    codigo,
                    codigo_barras,
                    categoria,
                    unidad_compra,
                    contenido_por_unidad,
                    unidad_contenido,
                    stock_actual,
                    stock_minimo,
                    item.imagen,
                    id,
                ],
            )
            .map_err(|e| format!("Error actualizando producto de inventario: {}", e))?;

            Ok("Producto de inventario actualizado correctamente.".to_string())
        }
        None => {
            conn.execute(
                "
                INSERT INTO inventario_items (
                    nombre,
                    descripcion,
                    codigo,
                    codigo_barras,
                    categoria,
                    unidad,
                    unidad_compra,
                    contenido_por_unidad,
                    unidad_contenido,
                    unidad_principal,
                    stock_actual,
                    stock_minimo,
                    imagen,
                    estado
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?6, ?7, ?8, ?8,
                    ?9, ?10, ?11, 'activo'
                )
                ",
                params![
                    nombre,
                    descripcion,
                    codigo,
                    codigo_barras,
                    categoria,
                    unidad_compra,
                    contenido_por_unidad,
                    unidad_contenido,
                    stock_actual,
                    stock_minimo,
                    item.imagen,
                ],
            )
            .map_err(|e| format!("Error creando producto de inventario: {}", e))?;

            Ok("Producto de inventario creado correctamente.".to_string())
        }
    }
}

#[tauri::command]
pub fn desactivar_inventario_item(app: AppHandle, id: i64) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tabla_inventario_items(&conn)?;

    conn.execute(
        "
        UPDATE inventario_items
        SET estado = 'inactivo',
            fecha_actualizacion = CURRENT_TIMESTAMP
        WHERE id = ?1
        ",
        params![id],
    )
    .map_err(|e| format!("Error desactivando producto de inventario: {}", e))?;

    Ok("Producto de inventario desactivado correctamente.".to_string())
}

#[tauri::command]
pub fn listar_compras_inventario_item(
    app: AppHandle,
    item_id: i64,
) -> Result<Vec<InventarioCompra>, String> {
    let conn = get_connection(&app)?;
    asegurar_tabla_inventario_items(&conn)?;

    let existe: i64 = conn
        .query_row(
            "
            SELECT COUNT(*)
            FROM inventario_items
            WHERE id = ?1
            ",
            params![item_id],
            |row| row.get(0),
        )
        .map_err(|e| format!("Error verificando producto de inventario: {}", e))?;

    if existe == 0 {
        return Err("No se encontró el producto de inventario.".to_string());
    }

    let mut stmt = conn
        .prepare(
            "
            SELECT
                id,
                inventario_item_id,
                COALESCE(cantidad_compra, 0),
                COALESCE(unidad_compra, 'unidad'),
                COALESCE(contenido_por_unidad, 1),
                COALESCE(unidad_contenido, 'unidad'),
                COALESCE(costo_compra, 0),
                COALESCE(stock_agregado, 0),
                COALESCE(fecha_compra, ''),
                observacion,
                COALESCE(estado, 'activo')
            FROM inventario_compras
            WHERE inventario_item_id = ?1
              AND COALESCE(estado, 'activo') = 'activo'
            ORDER BY fecha_compra DESC, id DESC
            ",
        )
        .map_err(|e| format!("Error preparando compras de inventario: {}", e))?;

    let rows = stmt
        .query_map(params![item_id], |row| {
            Ok(InventarioCompra {
                id: Some(row.get::<_, i64>(0)?),
                inventario_item_id: row.get(1)?,
                cantidad_compra: row.get(2)?,
                unidad_compra: row.get(3)?,
                contenido_por_unidad: row.get(4)?,
                unidad_contenido: row.get(5)?,
                costo_compra: row.get(6)?,
                stock_agregado: row.get(7)?,
                fecha_compra: row.get(8)?,
                observacion: row.get(9)?,
                estado: Some(row.get(10)?),
            })
        })
        .map_err(|e| format!("Error consultando compras de inventario: {}", e))?;

    let mut resultado = Vec::new();

    for row in rows {
        resultado.push(row.map_err(|e| format!("Error leyendo compra de inventario: {}", e))?);
    }

    Ok(resultado)
}

#[tauri::command]
pub fn registrar_compra_inventario(
    app: AppHandle,
    compra: NuevaCompraInventario,
) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tabla_inventario_items(&conn)?;

    if compra.inventario_item_id <= 0 {
        return Err("Producto de inventario inválido.".to_string());
    }

    let cantidad_compra = redondear_2(compra.cantidad_compra);

    if cantidad_compra <= 0.0 {
        return Err("La cantidad comprada debe ser mayor a cero.".to_string());
    }

    let unidad_compra = compra.unidad_compra.trim().to_string();
    let unidad_compra = if unidad_compra.is_empty() {
        "unidad".to_string()
    } else {
        unidad_compra
    };

    let contenido_por_unidad = redondear_2(compra.contenido_por_unidad);

    if contenido_por_unidad <= 0.0 {
        return Err("El contenido por presentación debe ser mayor a cero.".to_string());
    }

    let unidad_contenido = limpiar_unidad_contenido(compra.unidad_contenido);

    let costo_compra = redondear_2(compra.costo_compra);

    // Stock agregado en presentaciones.
    // Ejemplo: compré 10 bolsas => stock_agregado = 10.
    // El contenido total equivalente se calcula con:
    // cantidad_compra * contenido_por_unidad.
    let stock_agregado = cantidad_compra;

    let fecha_compra = compra.fecha_compra.trim().to_string();
    let fecha_compra = if fecha_compra.is_empty() {
        "Sin fecha".to_string()
    } else {
        fecha_compra
    };

    let observacion = limpiar_texto_opcional(compra.observacion);

    let existe: i64 = conn
        .query_row(
            "
            SELECT COUNT(*)
            FROM inventario_items
            WHERE id = ?1
              AND COALESCE(estado, 'activo') = 'activo'
            ",
            params![compra.inventario_item_id],
            |row| row.get(0),
        )
        .map_err(|e| format!("Error verificando producto de inventario: {}", e))?;

    if existe == 0 {
        return Err("No se encontró el producto de inventario activo.".to_string());
    }

    conn.execute(
        "
        INSERT INTO inventario_compras (
            inventario_item_id,
            cantidad_compra,
            unidad_compra,
            contenido_por_unidad,
            unidad_contenido,
            costo_compra,
            stock_agregado,
            fecha_compra,
            observacion,
            estado
        ) VALUES (
            ?1, ?2, ?3, ?4, ?5,
            ?6, ?7, ?8, ?9, 'activo'
        )
        ",
        params![
            compra.inventario_item_id,
            cantidad_compra,
            unidad_compra,
            contenido_por_unidad,
            unidad_contenido,
            costo_compra,
            stock_agregado,
            fecha_compra,
            observacion,
        ],
    )
    .map_err(|e| format!("Error registrando compra de inventario: {}", e))?;

    conn.execute(
        "
        UPDATE inventario_items
        SET stock_actual = COALESCE(stock_actual, 0) + ?1,
            unidad = ?2,
            unidad_compra = ?2,
            contenido_por_unidad = ?3,
            unidad_contenido = ?4,
            unidad_principal = ?4,
            fecha_actualizacion = CURRENT_TIMESTAMP
        WHERE id = ?5
        ",
        params![
            stock_agregado,
            unidad_compra,
            contenido_por_unidad,
            unidad_contenido,
            compra.inventario_item_id,
        ],
    )
    .map_err(|e| format!("Error actualizando stock de inventario: {}", e))?;

    Ok("Compra registrada correctamente. El stock fue actualizado.".to_string())
}




#[tauri::command]
pub fn actualizar_compra_inventario(
    app: AppHandle,
    compra: NuevaCompraInventario,
) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tabla_inventario_items(&conn)?;

    let compra_id = compra
        .id
        .ok_or_else(|| "No se recibió el ID de la compra a editar.".to_string())?;

    if compra_id <= 0 {
        return Err("Compra inválida.".to_string());
    }

    if compra.inventario_item_id <= 0 {
        return Err("Producto de inventario inválido.".to_string());
    }

    let cantidad_compra = redondear_2(compra.cantidad_compra);

    if cantidad_compra <= 0.0 {
        return Err("La cantidad comprada debe ser mayor a cero.".to_string());
    }

    let unidad_compra = compra.unidad_compra.trim().to_string();
    let unidad_compra = if unidad_compra.is_empty() {
        "unidad".to_string()
    } else {
        unidad_compra
    };

    let contenido_por_unidad = redondear_2(compra.contenido_por_unidad);

    if contenido_por_unidad <= 0.0 {
        return Err("El contenido por presentación debe ser mayor a cero.".to_string());
    }

    let unidad_contenido = limpiar_unidad_contenido(compra.unidad_contenido);
    let costo_compra = redondear_2(compra.costo_compra);

    // Stock en presentaciones: 5 bolsas = stock_agregado 5.
    let nuevo_stock_agregado = cantidad_compra;

    let fecha_compra = compra.fecha_compra.trim().to_string();
    let fecha_compra = if fecha_compra.is_empty() {
        "Sin fecha".to_string()
    } else {
        fecha_compra
    };

    let observacion = limpiar_texto_opcional(compra.observacion);

    let existe_producto: i64 = conn
        .query_row(
            "
            SELECT COUNT(*)
            FROM inventario_items
            WHERE id = ?1
              AND COALESCE(estado, 'activo') = 'activo'
            ",
            params![compra.inventario_item_id],
            |row| row.get(0),
        )
        .map_err(|e| format!("Error verificando producto de inventario: {}", e))?;

    if existe_producto == 0 {
        return Err("No se encontró el producto de inventario activo.".to_string());
    }

    let stock_anterior: f64 = match conn.query_row(
        "
        SELECT COALESCE(stock_agregado, cantidad_compra, 0)
        FROM inventario_compras
        WHERE id = ?1
          AND inventario_item_id = ?2
          AND COALESCE(estado, 'activo') = 'activo'
        ",
        params![compra_id, compra.inventario_item_id],
        |row| row.get(0),
    ) {
        Ok(valor) => valor,
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            return Err("No se encontró la compra activa para editar.".to_string());
        }
        Err(e) => {
            return Err(format!("Error verificando compra de inventario: {}", e));
        }
    };

    let diferencia_stock = redondear_2(nuevo_stock_agregado - stock_anterior);

    conn.execute(
        "
        UPDATE inventario_compras
        SET cantidad_compra = ?1,
            unidad_compra = ?2,
            contenido_por_unidad = ?3,
            unidad_contenido = ?4,
            costo_compra = ?5,
            stock_agregado = ?6,
            fecha_compra = ?7,
            observacion = ?8,
            estado = 'activo'
        WHERE id = ?9
          AND inventario_item_id = ?10
        ",
        params![
            cantidad_compra,
            unidad_compra,
            contenido_por_unidad,
            unidad_contenido,
            costo_compra,
            nuevo_stock_agregado,
            fecha_compra,
            observacion,
            compra_id,
            compra.inventario_item_id,
        ],
    )
    .map_err(|e| format!("Error actualizando compra de inventario: {}", e))?;

    conn.execute(
        "
        UPDATE inventario_items
        SET stock_actual = CASE
                WHEN COALESCE(stock_actual, 0) + ?1 < 0 THEN 0
                ELSE COALESCE(stock_actual, 0) + ?1
            END,
            unidad = ?2,
            unidad_compra = ?2,
            contenido_por_unidad = ?3,
            unidad_contenido = ?4,
            unidad_principal = ?4,
            fecha_actualizacion = CURRENT_TIMESTAMP
        WHERE id = ?5
        ",
        params![
            diferencia_stock,
            unidad_compra,
            contenido_por_unidad,
            unidad_contenido,
            compra.inventario_item_id,
        ],
    )
    .map_err(|e| format!("Error recalculando stock de inventario: {}", e))?;

    Ok("Compra actualizada correctamente. El stock fue recalculado.".to_string())
}

#[tauri::command]
pub fn eliminar_compra_inventario(
    app: AppHandle,
    id: i64,
    inventario_item_id: i64,
) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tabla_inventario_items(&conn)?;

    if id <= 0 {
        return Err("Compra inválida.".to_string());
    }

    if inventario_item_id <= 0 {
        return Err("Producto de inventario inválido.".to_string());
    }

    let stock_a_descontar: f64 = match conn.query_row(
        "
        SELECT COALESCE(stock_agregado, cantidad_compra, 0)
        FROM inventario_compras
        WHERE id = ?1
          AND inventario_item_id = ?2
          AND COALESCE(estado, 'activo') = 'activo'
        ",
        params![id, inventario_item_id],
        |row| row.get(0),
    ) {
        Ok(valor) => valor,
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            return Err("No se encontró la compra activa para eliminar.".to_string());
        }
        Err(e) => {
            return Err(format!("Error verificando compra de inventario: {}", e));
        }
    };

    conn.execute(
        "
        UPDATE inventario_compras
        SET estado = 'inactivo'
        WHERE id = ?1
          AND inventario_item_id = ?2
        ",
        params![id, inventario_item_id],
    )
    .map_err(|e| format!("Error eliminando compra de inventario: {}", e))?;

    conn.execute(
        "
        UPDATE inventario_items
        SET stock_actual = CASE
                WHEN COALESCE(stock_actual, 0) - ?1 < 0 THEN 0
                ELSE COALESCE(stock_actual, 0) - ?1
            END,
            fecha_actualizacion = CURRENT_TIMESTAMP
        WHERE id = ?2
        ",
        params![stock_a_descontar, inventario_item_id],
    )
    .map_err(|e| format!("Error descontando stock de inventario: {}", e))?;

    Ok("Compra eliminada correctamente. El stock fue descontado.".to_string())
}




// =========================================================
// PRODUCTOS PARA VENTA
// =========================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct ProductoVenta {
    pub id: Option<i64>,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub codigo: Option<String>,
    pub codigo_barras: Option<String>,
    pub categoria: Option<String>,

    // Se usa internamente para saber cómo descontar inventario.
    // En las tarjetas del frontend no es obligatorio mostrarlo.
    pub tipo_producto: String,

    // Para producto simple: un solo item de inventario.
    pub inventario_item_id: Option<i64>,
    pub inventario_nombre: Option<String>,
    pub inventario_imagen: Option<String>,
    pub cantidad_descuento: f64,
    pub unidad_descuento: String,

    pub precio_venta: f64,
    pub imagen: Option<String>,
    pub estado: Option<String>,
    pub fecha_creacion: Option<String>,
    pub fecha_actualizacion: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProductoVentaPayload {
    pub id: Option<i64>,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub codigo: Option<String>,
    pub codigo_barras: Option<String>,
    pub categoria: Option<String>,
    pub tipo_producto: String,
    pub inventario_item_id: Option<i64>,
    pub cantidad_descuento: f64,
    pub unidad_descuento: String,
    pub precio_venta: f64,
    pub imagen: Option<String>,
    pub estado: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecetaProductoVentaItem {
    pub id: Option<i64>,
    pub producto_venta_id: i64,
    pub inventario_item_id: i64,
    pub inventario_nombre: String,
    pub inventario_imagen: Option<String>,
    pub cantidad: f64,
    pub unidad: String,
    pub estado: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecetaProductoVentaPayload {
    pub id: Option<i64>,
    pub producto_venta_id: i64,
    pub inventario_item_id: i64,
    pub cantidad: f64,
    pub unidad: String,
}

fn asegurar_tablas_productos_venta(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS productos_venta (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nombre TEXT NOT NULL,
            descripcion TEXT,
            codigo TEXT,
            codigo_barras TEXT,
            categoria TEXT,
            inventario_item_id INTEGER,
            precio_venta REAL NOT NULL DEFAULT 0,
            imagen TEXT,
            estado TEXT NOT NULL DEFAULT 'activo',
            fecha_creacion TEXT,
            fecha_actualizacion TEXT,
            FOREIGN KEY (inventario_item_id) REFERENCES inventario_items(id)
        );

        CREATE TABLE IF NOT EXISTS productos_venta_receta (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            producto_venta_id INTEGER NOT NULL,
            inventario_item_id INTEGER NOT NULL,
            cantidad REAL NOT NULL DEFAULT 0,
            unidad TEXT NOT NULL DEFAULT 'unidad',
            estado TEXT NOT NULL DEFAULT 'activo',
            fecha_creacion TEXT,
            fecha_actualizacion TEXT,
            FOREIGN KEY (producto_venta_id) REFERENCES productos_venta(id),
            FOREIGN KEY (inventario_item_id) REFERENCES inventario_items(id)
        );
        ",
    )
    .map_err(|e| format!("Error creando tablas base de productos para venta: {}", e))?;

    if !columna_existe(conn, "productos_venta", "descripcion")? {
        conn.execute("ALTER TABLE productos_venta ADD COLUMN descripcion TEXT", [])
            .map_err(|e| format!("Error agregando descripcion a productos_venta: {}", e))?;
    }

    if !columna_existe(conn, "productos_venta", "codigo")? {
        conn.execute("ALTER TABLE productos_venta ADD COLUMN codigo TEXT", [])
            .map_err(|e| format!("Error agregando codigo a productos_venta: {}", e))?;
    }

    if !columna_existe(conn, "productos_venta", "codigo_barras")? {
        conn.execute("ALTER TABLE productos_venta ADD COLUMN codigo_barras TEXT", [])
            .map_err(|e| format!("Error agregando codigo_barras a productos_venta: {}", e))?;
    }

    if !columna_existe(conn, "productos_venta", "categoria")? {
        conn.execute("ALTER TABLE productos_venta ADD COLUMN categoria TEXT", [])
            .map_err(|e| format!("Error agregando categoria a productos_venta: {}", e))?;
    }

    if !columna_existe(conn, "productos_venta", "tipo_producto")? {
        conn.execute(
            "ALTER TABLE productos_venta ADD COLUMN tipo_producto TEXT NOT NULL DEFAULT 'simple'",
            [],
        )
        .map_err(|e| format!("Error agregando tipo_producto a productos_venta: {}", e))?;
    }

    if !columna_existe(conn, "productos_venta", "inventario_item_id")? {
        conn.execute(
            "ALTER TABLE productos_venta ADD COLUMN inventario_item_id INTEGER",
            [],
        )
        .map_err(|e| format!("Error agregando inventario_item_id a productos_venta: {}", e))?;
    }

    if !columna_existe(conn, "productos_venta", "cantidad_descuento")? {
        conn.execute(
            "ALTER TABLE productos_venta ADD COLUMN cantidad_descuento REAL NOT NULL DEFAULT 1",
            [],
        )
        .map_err(|e| format!("Error agregando cantidad_descuento a productos_venta: {}", e))?;
    }

    if !columna_existe(conn, "productos_venta", "unidad_descuento")? {
        conn.execute(
            "ALTER TABLE productos_venta ADD COLUMN unidad_descuento TEXT NOT NULL DEFAULT 'unidad'",
            [],
        )
        .map_err(|e| format!("Error agregando unidad_descuento a productos_venta: {}", e))?;
    }

    if !columna_existe(conn, "productos_venta", "precio_venta")? {
        conn.execute(
            "ALTER TABLE productos_venta ADD COLUMN precio_venta REAL NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| format!("Error agregando precio_venta a productos_venta: {}", e))?;
    }

    if !columna_existe(conn, "productos_venta", "imagen")? {
        conn.execute("ALTER TABLE productos_venta ADD COLUMN imagen TEXT", [])
            .map_err(|e| format!("Error agregando imagen a productos_venta: {}", e))?;
    }

    if !columna_existe(conn, "productos_venta", "estado")? {
        conn.execute(
            "ALTER TABLE productos_venta ADD COLUMN estado TEXT NOT NULL DEFAULT 'activo'",
            [],
        )
        .map_err(|e| format!("Error agregando estado a productos_venta: {}", e))?;
    }

    if !columna_existe(conn, "productos_venta", "fecha_creacion")? {
        conn.execute(
            "ALTER TABLE productos_venta ADD COLUMN fecha_creacion TEXT",
            [],
        )
        .map_err(|e| format!("Error agregando fecha_creacion a productos_venta: {}", e))?;
    }

    if !columna_existe(conn, "productos_venta", "fecha_actualizacion")? {
        conn.execute(
            "ALTER TABLE productos_venta ADD COLUMN fecha_actualizacion TEXT",
            [],
        )
        .map_err(|e| format!("Error agregando fecha_actualizacion a productos_venta: {}", e))?;
    }

    conn.execute(
        "
        UPDATE productos_venta
        SET tipo_producto = 'simple'
        WHERE tipo_producto IS NULL OR TRIM(tipo_producto) = ''
        ",
        [],
    )
    .ok();

    conn.execute(
        "
        UPDATE productos_venta
        SET cantidad_descuento = 1
        WHERE cantidad_descuento IS NULL OR cantidad_descuento <= 0
        ",
        [],
    )
    .ok();

    conn.execute(
        "
        UPDATE productos_venta
        SET unidad_descuento = 'unidad'
        WHERE unidad_descuento IS NULL OR TRIM(unidad_descuento) = ''
        ",
        [],
    )
    .ok();

    conn.execute_batch(
        "
        CREATE INDEX IF NOT EXISTS idx_productos_venta_nombre
        ON productos_venta(nombre);

        CREATE INDEX IF NOT EXISTS idx_productos_venta_codigo
        ON productos_venta(codigo);

        CREATE INDEX IF NOT EXISTS idx_productos_venta_codigo_barras
        ON productos_venta(codigo_barras);

        CREATE INDEX IF NOT EXISTS idx_productos_venta_estado
        ON productos_venta(estado);

        CREATE INDEX IF NOT EXISTS idx_productos_venta_tipo
        ON productos_venta(tipo_producto);

        CREATE INDEX IF NOT EXISTS idx_productos_venta_receta_producto
        ON productos_venta_receta(producto_venta_id);

        CREATE INDEX IF NOT EXISTS idx_productos_venta_receta_inventario
        ON productos_venta_receta(inventario_item_id);
        ",
    )
    .map_err(|e| format!("Error creando índices de productos para venta: {}", e))?;

    Ok(())
}
#[tauri::command]
pub fn listar_productos_venta(app: AppHandle) -> Result<Vec<ProductoVenta>, String> {
    let conn = get_connection(&app)?;
    asegurar_tabla_inventario_items(&conn)?;
    asegurar_tablas_productos_venta(&conn)?;

    let mut stmt = conn
        .prepare(
            "
            SELECT
                p.id,
                p.nombre,
                p.descripcion,
                p.codigo,
                p.codigo_barras,
                p.categoria,
                COALESCE(p.tipo_producto, 'simple'),
                p.inventario_item_id,
                i.nombre AS inventario_nombre,
                i.imagen AS inventario_imagen,
                COALESCE(p.cantidad_descuento, 1),
                COALESCE(p.unidad_descuento, 'unidad'),
                COALESCE(p.precio_venta, 0),
                p.imagen,
                COALESCE(p.estado, 'activo'),
                COALESCE(p.fecha_creacion, ''),
                COALESCE(p.fecha_actualizacion, '')
            FROM productos_venta p
            LEFT JOIN inventario_items i ON i.id = p.inventario_item_id
            WHERE COALESCE(p.estado, 'activo') = 'activo'
            ORDER BY p.nombre COLLATE NOCASE ASC
            ",
        )
        .map_err(|e| format!("Error preparando productos para venta: {}", e))?;

    let rows = stmt
        .query_map([], |row| {
            Ok(ProductoVenta {
                id: Some(row.get::<_, i64>(0)?),
                nombre: row.get(1)?,
                descripcion: row.get(2)?,
                codigo: row.get(3)?,
                codigo_barras: row.get(4)?,
                categoria: row.get(5)?,
                tipo_producto: row.get(6)?,
                inventario_item_id: row.get(7)?,
                inventario_nombre: row.get(8)?,
                inventario_imagen: row.get(9)?,
                cantidad_descuento: row.get(10)?,
                unidad_descuento: row.get(11)?,
                precio_venta: row.get(12)?,
                imagen: row.get(13)?,
                estado: Some(row.get(14)?),
                fecha_creacion: Some(row.get(15)?),
                fecha_actualizacion: Some(row.get(16)?),
            })
        })
        .map_err(|e| format!("Error consultando productos para venta: {}", e))?;

    let mut productos = Vec::new();

    for row in rows {
        productos.push(row.map_err(|e| format!("Error leyendo producto para venta: {}", e))?);
    }

    Ok(productos)
}

#[tauri::command]
pub fn guardar_producto_venta(
    app: AppHandle,
    producto: ProductoVentaPayload,
) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tabla_inventario_items(&conn)?;
    asegurar_tablas_productos_venta(&conn)?;

    let tipo_producto = producto.tipo_producto.trim().to_lowercase();

    if tipo_producto != "simple" && tipo_producto != "compuesto" {
        return Err("Debe seleccionar si el producto es simple o compuesto.".to_string());
    }

    if producto.precio_venta < 0.0 {
        return Err("El precio de venta no puede ser negativo.".to_string());
    }

    let descripcion = limpiar_texto_opcional(producto.descripcion);
    let codigo = limpiar_texto_opcional(producto.codigo);
    let codigo_barras = limpiar_texto_opcional(producto.codigo_barras);
    let categoria = limpiar_texto_opcional(producto.categoria);
    let estado = producto
        .estado
        .unwrap_or_else(|| "activo".to_string());

    let mut inventario_item_id = producto.inventario_item_id;
    let mut cantidad_descuento = redondear_2(producto.cantidad_descuento);
    let mut unidad_descuento = producto.unidad_descuento.trim().to_string();
    let mut imagen = producto.imagen;
    let mut nombre_final = producto.nombre.trim().to_string();

    if tipo_producto == "simple" {
        let inventario_id = inventario_item_id.unwrap_or(0);

        if inventario_id <= 0 {
            return Err(
                "Para un producto simple debes seleccionar un producto de inventario."
                    .to_string(),
            );
        }

        if cantidad_descuento <= 0.0 {
            return Err("La cantidad a descontar debe ser mayor a cero.".to_string());
        }

        let fila = conn
            .query_row(
                "
                SELECT nombre
                FROM inventario_items
                WHERE id = ?1
                  AND COALESCE(estado, 'activo') = 'activo'
                ",
                params![inventario_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                    ))
                },
            )
            .map_err(|_| {
                "El producto de inventario seleccionado no existe o está inactivo."
                    .to_string()
            })?;

        let nombre_inventario = fila.0.trim().to_string();

        if nombre_inventario.is_empty() {
            return Err("El producto de inventario no tiene un nombre válido.".to_string());
        }

        if nombre_final.is_empty() {
            nombre_final = nombre_inventario;
        }

        if unidad_descuento.is_empty() {
            unidad_descuento = "unidad".to_string();
        }

        // Para producto simple no guardamos imagen propia;
        // se usará la imagen del inventario.
        imagen = None;
    } else {
        if nombre_final.is_empty() {
            return Err("El nombre del producto compuesto es obligatorio.".to_string());
        }

        inventario_item_id = None;
        cantidad_descuento = 0.0;
        unidad_descuento = "".to_string();
    }

    match producto.id {
        Some(id) => {
            conn.execute(
                "
                UPDATE productos_venta
                SET nombre = ?1,
                    descripcion = ?2,
                    codigo = ?3,
                    codigo_barras = ?4,
                    categoria = ?5,
                    tipo_producto = ?6,
                    inventario_item_id = ?7,
                    cantidad_descuento = ?8,
                    unidad_descuento = ?9,
                    precio_venta = ?10,
                    imagen = ?11,
                    estado = ?12,
                    fecha_actualizacion = CURRENT_TIMESTAMP
                WHERE id = ?13
                ",
                params![
                    nombre_final,
                    descripcion,
                    codigo,
                    codigo_barras,
                    categoria,
                    tipo_producto,
                    inventario_item_id,
                    cantidad_descuento,
                    unidad_descuento,
                    producto.precio_venta,
                    imagen,
                    estado,
                    id,
                ],
            )
            .map_err(|e| format!("Error actualizando producto para venta: {}", e))?;

            Ok("Producto actualizado correctamente.".to_string())
        }
        None => {
            conn.execute(
                "
                INSERT INTO productos_venta (
                    nombre,
                    descripcion,
                    codigo,
                    codigo_barras,
                    categoria,
                    tipo_producto,
                    inventario_item_id,
                    cantidad_descuento,
                    unidad_descuento,
                    precio_venta,
                    imagen,
                    estado,
                    fecha_creacion,
                    fecha_actualizacion
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5,
                    ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                    CURRENT_TIMESTAMP, CURRENT_TIMESTAMP
                )
                ",
                params![
                    nombre_final,
                    descripcion,
                    codigo,
                    codigo_barras,
                    categoria,
                    tipo_producto,
                    inventario_item_id,
                    cantidad_descuento,
                    unidad_descuento,
                    producto.precio_venta,
                    imagen,
                    estado,
                ],
            )
            .map_err(|e| format!("Error creando producto para venta: {}", e))?;

            Ok("Producto creado correctamente.".to_string())
        }
    }
}

#[tauri::command]
pub fn desactivar_producto_venta(app: AppHandle, id: i64) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_productos_venta(&conn)?;

    if id <= 0 {
        return Err("Producto inválido.".to_string());
    }

    let filas = conn
        .execute(
            "
            UPDATE productos_venta
            SET estado = 'inactivo',
                fecha_actualizacion = CURRENT_TIMESTAMP
            WHERE id = ?1
            ",
            params![id],
        )
        .map_err(|e| format!("Error desactivando producto: {}", e))?;

    if filas == 0 {
        return Err("No se encontró el producto para desactivar.".to_string());
    }

    Ok("Producto desactivado correctamente.".to_string())
}

#[tauri::command]
pub fn listar_receta_producto_venta(
    app: AppHandle,
    producto_venta_id: i64,
) -> Result<Vec<RecetaProductoVentaItem>, String> {
    let conn = get_connection(&app)?;
    asegurar_tabla_inventario_items(&conn)?;
    asegurar_tablas_productos_venta(&conn)?;

    let mut stmt = conn
        .prepare(
            "
            SELECT
                r.id,
                r.producto_venta_id,
                r.inventario_item_id,
                i.nombre,
                i.imagen,
                COALESCE(r.cantidad, 0),
                COALESCE(r.unidad, 'unidad'),
                COALESCE(r.estado, 'activo')
            FROM productos_venta_receta r
            INNER JOIN inventario_items i ON i.id = r.inventario_item_id
            WHERE r.producto_venta_id = ?1
              AND COALESCE(r.estado, 'activo') = 'activo'
            ORDER BY i.nombre COLLATE NOCASE ASC
            ",
        )
        .map_err(|e| format!("Error preparando receta del producto: {}", e))?;

    let rows = stmt
        .query_map(params![producto_venta_id], |row| {
            Ok(RecetaProductoVentaItem {
                id: Some(row.get::<_, i64>(0)?),
                producto_venta_id: row.get(1)?,
                inventario_item_id: row.get(2)?,
                inventario_nombre: row.get(3)?,
                inventario_imagen: row.get(4)?,
                cantidad: row.get(5)?,
                unidad: row.get(6)?,
                estado: Some(row.get(7)?),
            })
        })
        .map_err(|e| format!("Error consultando receta del producto: {}", e))?;

    let mut receta = Vec::new();

    for row in rows {
        receta.push(row.map_err(|e| format!("Error leyendo receta del producto: {}", e))?);
    }

    Ok(receta)
}

#[tauri::command]
pub fn guardar_receta_producto_venta(
    app: AppHandle,
    item: RecetaProductoVentaPayload,
) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tabla_inventario_items(&conn)?;
    asegurar_tablas_productos_venta(&conn)?;

    if item.producto_venta_id <= 0 {
        return Err("Producto para venta inválido.".to_string());
    }

    if item.inventario_item_id <= 0 {
        return Err("Debe seleccionar un producto de inventario.".to_string());
    }

    let cantidad = redondear_2(item.cantidad);

    if cantidad <= 0.0 {
        return Err("La cantidad debe ser mayor a cero.".to_string());
    }

    let unidad = item.unidad.trim().to_string();

    if unidad.is_empty() {
        return Err("Debe ingresar la unidad de descuento.".to_string());
    }

    let existe_producto: i64 = conn
        .query_row(
            "
            SELECT COUNT(*)
            FROM productos_venta
            WHERE id = ?1
              AND COALESCE(estado, 'activo') = 'activo'
            ",
            params![item.producto_venta_id],
            |row| row.get(0),
        )
        .map_err(|e| format!("Error verificando producto para venta: {}", e))?;

    if existe_producto == 0 {
        return Err("No se encontró el producto para venta.".to_string());
    }

    let existe_inventario: i64 = conn
        .query_row(
            "
            SELECT COUNT(*)
            FROM inventario_items
            WHERE id = ?1
              AND COALESCE(estado, 'activo') = 'activo'
            ",
            params![item.inventario_item_id],
            |row| row.get(0),
        )
        .map_err(|e| format!("Error verificando inventario: {}", e))?;

    if existe_inventario == 0 {
        return Err("No se encontró el producto de inventario activo.".to_string());
    }

    // Si el producto tiene receta, debe comportarse como compuesto.
    conn.execute(
        "
        UPDATE productos_venta
        SET tipo_producto = 'compuesto',
            inventario_item_id = NULL,
            cantidad_descuento = 0,
            unidad_descuento = '',
            fecha_actualizacion = CURRENT_TIMESTAMP
        WHERE id = ?1
        ",
        params![item.producto_venta_id],
    )
    .map_err(|e| format!("Error marcando producto como compuesto: {}", e))?;

    match item.id {
        Some(id) => {
            conn.execute(
                "
                UPDATE productos_venta_receta
                SET inventario_item_id = ?1,
                    cantidad = ?2,
                    unidad = ?3,
                    estado = 'activo',
                    fecha_actualizacion = CURRENT_TIMESTAMP
                WHERE id = ?4
                  AND producto_venta_id = ?5
                ",
                params![
                    item.inventario_item_id,
                    cantidad,
                    unidad,
                    id,
                    item.producto_venta_id,
                ],
            )
            .map_err(|e| format!("Error actualizando insumo de receta: {}", e))?;

            Ok("Insumo actualizado correctamente.".to_string())
        }
        None => {
            conn.execute(
                "
                INSERT INTO productos_venta_receta (
                    producto_venta_id,
                    inventario_item_id,
                    cantidad,
                    unidad,
                    estado
                ) VALUES (
                    ?1, ?2, ?3, ?4, 'activo'
                )
                ",
                params![
                    item.producto_venta_id,
                    item.inventario_item_id,
                    cantidad,
                    unidad,
                ],
            )
            .map_err(|e| format!("Error agregando insumo a la receta: {}", e))?;

            Ok("Insumo agregado correctamente.".to_string())
        }
    }
}

#[tauri::command]
pub fn eliminar_receta_producto_venta(app: AppHandle, id: i64) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_productos_venta(&conn)?;

    if id <= 0 {
        return Err("Insumo inválido.".to_string());
    }

    let filas = conn
        .execute(
            "
            UPDATE productos_venta_receta
            SET estado = 'inactivo',
                fecha_actualizacion = CURRENT_TIMESTAMP
            WHERE id = ?1
            ",
            params![id],
        )
        .map_err(|e| format!("Error eliminando insumo de receta: {}", e))?;

    if filas == 0 {
        return Err("No se encontró el insumo de receta.".to_string());
    }

    Ok("Insumo eliminado correctamente.".to_string())
}
// =========================================================
// VENTAS POS CON DESCUENTO AUTOMÁTICO DE INVENTARIO
// =========================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct VentaPosPayload {
    pub usuario_id: Option<i64>,
    pub cliente_id: Option<i64>,
    pub cliente_nombre: Option<String>,
    pub metodo_pago: Option<String>,
    pub descuento_total: Option<f64>,
    pub comprobante_qr: Option<String>,
    pub observacion: Option<String>,
    pub items: Vec<VentaPosDetallePayload>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct VentaPosDetallePayload {
    #[serde(alias = "productoId", alias = "producto_venta_id")]
    pub producto_id: i64,
    pub nombre: Option<String>,
    pub cantidad: f64,
    #[serde(alias = "precioUnitario")]
    pub precio_unitario: f64,
    pub descuento: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct VentaPosRespuesta {
    pub venta_id: i64,
    pub mensaje: String,
}

fn normalizar_unidad(valor: &str) -> String {
    valor
        .trim()
        .to_lowercase()
        .replace('á', "a")
        .replace('é', "e")
        .replace('í', "i")
        .replace('ó', "o")
        .replace('ú', "u")
        .replace("kilogramos", "kg")
        .replace("kilogramo", "kg")
        .replace("kilos", "kg")
        .replace("kilo", "kg")
        .replace("gramos", "g")
        .replace("gramo", "g")
        .replace("miligramos", "mg")
        .replace("miligramo", "mg")
        .replace("litros", "l")
        .replace("litro", "l")
        .replace("mililitros", "ml")
        .replace("mililitro", "ml")
        .replace("unidades", "unidad")
        .replace("unidads", "unidad")
        .replace("unds", "unidad")
        .replace("und", "unidad")
        .replace("u.", "unidad")
        .replace("u", "unidad")
}

fn convertir_unidad(cantidad: f64, unidad_origen: &str, unidad_destino: &str) -> Result<f64, String> {
    let origen = normalizar_unidad(unidad_origen);
    let destino = normalizar_unidad(unidad_destino);

    if origen == destino {
        return Ok(cantidad);
    }

    match (origen.as_str(), destino.as_str()) {
        ("kg", "g") => Ok(cantidad * 1000.0),
        ("kg", "mg") => Ok(cantidad * 1_000_000.0),
        ("g", "kg") => Ok(cantidad / 1000.0),
        ("g", "mg") => Ok(cantidad * 1000.0),
        ("mg", "g") => Ok(cantidad / 1000.0),
        ("mg", "kg") => Ok(cantidad / 1_000_000.0),

        ("l", "ml") => Ok(cantidad * 1000.0),
        ("ml", "l") => Ok(cantidad / 1000.0),

        ("unidad", "unid") => Ok(cantidad),
        ("unid", "unidad") => Ok(cantidad),

        _ => Err(format!(
            "No existe conversión válida entre '{}' y '{}'. Revisa las unidades del inventario o de la receta.",
            unidad_origen, unidad_destino
        )),
    }
}

fn calcular_descuento_en_presentaciones(
    cantidad: f64,
    unidad_descuento: &str,
    unidad_presentacion: &str,
    contenido_por_unidad: f64,
    unidad_contenido: &str,
    nombre_inventario: &str,
) -> Result<f64, String> {
    if cantidad <= 0.0 {
        return Err("La cantidad a descontar debe ser mayor a cero.".to_string());
    }

    if contenido_por_unidad <= 0.0 {
        return Err(format!(
            "El producto de inventario '{}' tiene contenido por presentación inválido.",
            nombre_inventario
        ));
    }

    let unidad_descuento_normalizada = normalizar_unidad(unidad_descuento);
    let unidad_presentacion_normalizada = normalizar_unidad(unidad_presentacion);

    if unidad_descuento_normalizada == unidad_presentacion_normalizada {
        return Ok(redondear_2(cantidad));
    }

    let cantidad_en_unidad_contenido =
        convertir_unidad(cantidad, unidad_descuento, unidad_contenido)?;

    let descuento_en_presentaciones = cantidad_en_unidad_contenido / contenido_por_unidad;

    if descuento_en_presentaciones <= 0.0 {
        return Err(format!(
            "No se pudo calcular el descuento para '{}'.",
            nombre_inventario
        ));
    }

    Ok(redondear_2(descuento_en_presentaciones))
}
fn asegurar_tablas_ventas_pos(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS ventas (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            fecha TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            usuario_id INTEGER,
            cliente_id INTEGER,
            cliente_nombre TEXT,
            subtotal REAL NOT NULL DEFAULT 0,
            descuento_total REAL NOT NULL DEFAULT 0,
            total REAL NOT NULL DEFAULT 0,
            metodo_pago TEXT NOT NULL DEFAULT 'Efectivo',
            metodo_pago_id INTEGER NOT NULL DEFAULT 1,
            comprobante_qr TEXT,
            qr_adjuntado TEXT,
            observacion TEXT,
            estado TEXT NOT NULL DEFAULT 'completada'
        );

        CREATE TABLE IF NOT EXISTS ventas_detalle (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            venta_id INTEGER NOT NULL,
            producto_id INTEGER NOT NULL DEFAULT 0,
            producto_venta_id INTEGER,
            nombre_producto TEXT,
            cantidad REAL NOT NULL DEFAULT 0,
            precio_unitario REAL NOT NULL DEFAULT 0,
            descuento REAL NOT NULL DEFAULT 0,
            subtotal REAL NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS inventario_movimientos (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            producto_id INTEGER,
            inventario_item_id INTEGER,
            usuario_id INTEGER,
            tipo TEXT NOT NULL DEFAULT '',
            tipo_movimiento TEXT,
            cantidad REAL NOT NULL DEFAULT 0,
            unidad TEXT NOT NULL DEFAULT '',
            unidad_id INTEGER,
            motivo TEXT,
            referencia_id INTEGER,
            fecha TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        ",
    )
    .map_err(|e| format!("Error creando tablas base de ventas POS: {}", e))?;

    if !columna_existe(conn, "ventas", "cliente_nombre")? {
        conn.execute("ALTER TABLE ventas ADD COLUMN cliente_nombre TEXT", [])
            .map_err(|e| format!("Error agregando cliente_nombre a ventas: {}", e))?;
    }

    if !columna_existe(conn, "ventas", "metodo_pago")? {
        conn.execute(
            "ALTER TABLE ventas ADD COLUMN metodo_pago TEXT NOT NULL DEFAULT 'Efectivo'",
            [],
        )
        .map_err(|e| format!("Error agregando metodo_pago a ventas: {}", e))?;
    }

    if !columna_existe(conn, "ventas", "metodo_pago_id")? {
        conn.execute(
            "ALTER TABLE ventas ADD COLUMN metodo_pago_id INTEGER NOT NULL DEFAULT 1",
            [],
        )
        .map_err(|e| format!("Error agregando metodo_pago_id a ventas: {}", e))?;
    }

    if !columna_existe(conn, "ventas", "comprobante_qr")? {
        conn.execute("ALTER TABLE ventas ADD COLUMN comprobante_qr TEXT", [])
            .map_err(|e| format!("Error agregando comprobante_qr a ventas: {}", e))?;
    }

    if !columna_existe(conn, "ventas", "qr_adjuntado")? {
        conn.execute("ALTER TABLE ventas ADD COLUMN qr_adjuntado TEXT", [])
            .map_err(|e| format!("Error agregando qr_adjuntado a ventas: {}", e))?;
    }

    if !columna_existe(conn, "ventas", "observacion")? {
        conn.execute("ALTER TABLE ventas ADD COLUMN observacion TEXT", [])
            .map_err(|e| format!("Error agregando observacion a ventas: {}", e))?;
    }

    if !columna_existe(conn, "ventas", "estado")? {
        conn.execute(
            "ALTER TABLE ventas ADD COLUMN estado TEXT NOT NULL DEFAULT 'completada'",
            [],
        )
        .map_err(|e| format!("Error agregando estado a ventas: {}", e))?;
    }

    if !columna_existe(conn, "ventas_detalle", "producto_id")? {
        conn.execute(
            "ALTER TABLE ventas_detalle ADD COLUMN producto_id INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| format!("Error agregando producto_id a ventas_detalle: {}", e))?;
    }

    if !columna_existe(conn, "ventas_detalle", "producto_venta_id")? {
        conn.execute("ALTER TABLE ventas_detalle ADD COLUMN producto_venta_id INTEGER", [])
            .map_err(|e| format!("Error agregando producto_venta_id a ventas_detalle: {}", e))?;
    }

    if !columna_existe(conn, "ventas_detalle", "nombre_producto")? {
        conn.execute("ALTER TABLE ventas_detalle ADD COLUMN nombre_producto TEXT", [])
            .map_err(|e| format!("Error agregando nombre_producto a ventas_detalle: {}", e))?;
    }

    if !columna_existe(conn, "ventas_detalle", "cantidad")? {
        conn.execute(
            "ALTER TABLE ventas_detalle ADD COLUMN cantidad REAL NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| format!("Error agregando cantidad a ventas_detalle: {}", e))?;
    }

    if !columna_existe(conn, "ventas_detalle", "precio_unitario")? {
        conn.execute(
            "ALTER TABLE ventas_detalle ADD COLUMN precio_unitario REAL NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| format!("Error agregando precio_unitario a ventas_detalle: {}", e))?;
    }

    if !columna_existe(conn, "ventas_detalle", "descuento")? {
        conn.execute(
            "ALTER TABLE ventas_detalle ADD COLUMN descuento REAL NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| format!("Error agregando descuento a ventas_detalle: {}", e))?;
    }

    if !columna_existe(conn, "ventas_detalle", "subtotal")? {
        conn.execute(
            "ALTER TABLE ventas_detalle ADD COLUMN subtotal REAL NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| format!("Error agregando subtotal a ventas_detalle: {}", e))?;
    }

    if !columna_existe(conn, "inventario_movimientos", "producto_id")? {
        conn.execute(
            "ALTER TABLE inventario_movimientos ADD COLUMN producto_id INTEGER",
            [],
        )
        .map_err(|e| format!("Error agregando producto_id a inventario_movimientos: {}", e))?;
    }

    if !columna_existe(conn, "inventario_movimientos", "inventario_item_id")? {
        conn.execute(
            "ALTER TABLE inventario_movimientos ADD COLUMN inventario_item_id INTEGER",
            [],
        )
        .map_err(|e| {
            format!(
                "Error agregando inventario_item_id a inventario_movimientos: {}",
                e
            )
        })?;
    }

    if !columna_existe(conn, "inventario_movimientos", "usuario_id")? {
        conn.execute(
            "ALTER TABLE inventario_movimientos ADD COLUMN usuario_id INTEGER",
            [],
        )
        .map_err(|e| format!("Error agregando usuario_id a inventario_movimientos: {}", e))?;
    }

    if !columna_existe(conn, "inventario_movimientos", "tipo")? {
        conn.execute(
            "ALTER TABLE inventario_movimientos ADD COLUMN tipo TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|e| format!("Error agregando tipo a inventario_movimientos: {}", e))?;
    }

    if !columna_existe(conn, "inventario_movimientos", "tipo_movimiento")? {
        conn.execute(
            "ALTER TABLE inventario_movimientos ADD COLUMN tipo_movimiento TEXT",
            [],
        )
        .map_err(|e| {
            format!(
                "Error agregando tipo_movimiento a inventario_movimientos: {}",
                e
            )
        })?;
    }

    if !columna_existe(conn, "inventario_movimientos", "cantidad")? {
        conn.execute(
            "ALTER TABLE inventario_movimientos ADD COLUMN cantidad REAL NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| format!("Error agregando cantidad a inventario_movimientos: {}", e))?;
    }

    if !columna_existe(conn, "inventario_movimientos", "unidad")? {
        conn.execute(
            "ALTER TABLE inventario_movimientos ADD COLUMN unidad TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|e| format!("Error agregando unidad a inventario_movimientos: {}", e))?;
    }

    if !columna_existe(conn, "inventario_movimientos", "unidad_id")? {
        conn.execute(
            "ALTER TABLE inventario_movimientos ADD COLUMN unidad_id INTEGER",
            [],
        )
        .map_err(|e| format!("Error agregando unidad_id a inventario_movimientos: {}", e))?;
    }

    if !columna_existe(conn, "inventario_movimientos", "motivo")? {
        conn.execute(
            "ALTER TABLE inventario_movimientos ADD COLUMN motivo TEXT",
            [],
        )
        .map_err(|e| format!("Error agregando motivo a inventario_movimientos: {}", e))?;
    }

    if !columna_existe(conn, "inventario_movimientos", "referencia_id")? {
        conn.execute(
            "ALTER TABLE inventario_movimientos ADD COLUMN referencia_id INTEGER",
            [],
        )
        .map_err(|e| format!("Error agregando referencia_id a inventario_movimientos: {}", e))?;
    }

    if !columna_existe(conn, "inventario_movimientos", "fecha")? {
        conn.execute(
            "ALTER TABLE inventario_movimientos ADD COLUMN fecha TEXT",
            [],
        )
        .map_err(|e| format!("Error agregando fecha a inventario_movimientos: {}", e))?;
    }

    conn.execute_batch(
        "
        CREATE INDEX IF NOT EXISTS idx_ventas_fecha_pos
        ON ventas(fecha);

        CREATE INDEX IF NOT EXISTS idx_ventas_usuario_pos
        ON ventas(usuario_id);

        CREATE INDEX IF NOT EXISTS idx_ventas_metodo_pago_pos
        ON ventas(metodo_pago_id);

        CREATE INDEX IF NOT EXISTS idx_ventas_detalle_venta_pos
        ON ventas_detalle(venta_id);

        CREATE INDEX IF NOT EXISTS idx_ventas_detalle_producto_pos
        ON ventas_detalle(producto_id);

        CREATE INDEX IF NOT EXISTS idx_inventario_movimientos_item_pos
        ON inventario_movimientos(inventario_item_id);

        CREATE INDEX IF NOT EXISTS idx_inventario_movimientos_producto_pos
        ON inventario_movimientos(producto_id);

        CREATE INDEX IF NOT EXISTS idx_inventario_movimientos_referencia_pos
        ON inventario_movimientos(referencia_id);
        ",
    )
    .map_err(|e| format!("Error creando índices de ventas POS: {}", e))?;

    Ok(())
}

#[tauri::command]
pub fn crear_venta(app: AppHandle, venta: VentaPosPayload) -> Result<VentaPosRespuesta, String> {
    let mut conn = get_connection(&app)?;

    asegurar_tabla_inventario_items(&conn)?;
    asegurar_tablas_productos_venta(&conn)?;
    asegurar_tablas_ventas_pos(&conn)?;

    if venta.items.is_empty() {
        return Err("No hay productos en el carrito.".to_string());
    }

    let usuario_id = venta.usuario_id.unwrap_or(1);
    let cliente_id = venta.cliente_id;
    let cliente_nombre = venta
        .cliente_nombre
        .unwrap_or_else(|| "Cliente".to_string())
        .trim()
        .to_string();

    let cliente_nombre = if cliente_nombre.is_empty() {
        "Cliente".to_string()
    } else {
        cliente_nombre
    };

    let metodo_pago = venta
        .metodo_pago
        .unwrap_or_else(|| "Efectivo".to_string())
        .trim()
        .to_string();

    let metodo_pago = if metodo_pago.is_empty() {
        "Efectivo".to_string()
    } else {
        metodo_pago
    };

    let descuento_total = redondear_2(venta.descuento_total.unwrap_or(0.0));
    let comprobante_qr = venta.comprobante_qr;
    let observacion = venta.observacion;

    let tx = conn
        .transaction()
        .map_err(|e| format!("Error iniciando transacción de venta: {}", e))?;

    let mut subtotal_venta = 0.0;

    for item in &venta.items {
        if item.producto_id <= 0 {
            return Err("Producto inválido en el carrito.".to_string());
        }

        if item.cantidad <= 0.0 {
            return Err("La cantidad vendida debe ser mayor a cero.".to_string());
        }

        if item.precio_unitario < 0.0 {
            return Err("El precio unitario no puede ser negativo.".to_string());
        }

        let descuento_item = redondear_2(item.descuento.unwrap_or(0.0));
        let subtotal_item = redondear_2((item.cantidad * item.precio_unitario) - descuento_item);

        if subtotal_item < 0.0 {
            return Err("El subtotal de un producto no puede ser negativo.".to_string());
        }

        subtotal_venta += subtotal_item;
    }

    subtotal_venta = redondear_2(subtotal_venta);
    let total_venta = redondear_2(subtotal_venta - descuento_total);

    if total_venta < 0.0 {
        return Err("El total de la venta no puede ser negativo.".to_string());
    }

    let metodo_pago_id: i64 = match metodo_pago.trim().to_lowercase().as_str() {
    "efectivo" => 1,
    "qr" => 2,
    "transferencia" => 3,
    "tarjeta" => 4,
    _ => 1,
};

tx.execute(
    "
    INSERT INTO ventas (
        fecha,
        usuario_id,
        cliente_id,
        cliente_nombre,
        subtotal,
        descuento_total,
        total,
        metodo_pago,
        metodo_pago_id,
        comprobante_qr,
        qr_adjuntado,
        observacion,
        estado
    ) VALUES (
        CURRENT_TIMESTAMP,
        ?1,
        ?2,
        ?3,
        ?4,
        ?5,
        ?6,
        ?7,
        ?8,
        ?9,
        ?9,
        ?10,
        'completada'
    )
    ",
    params![
        usuario_id,
        cliente_id,
        cliente_nombre,
        subtotal_venta,
        descuento_total,
        total_venta,
        metodo_pago,
        metodo_pago_id,
        comprobante_qr,
        observacion,
    ],
)
.map_err(|e| format!("Error registrando venta: {}", e))?;


    let venta_id = tx.last_insert_rowid();

    for item in &venta.items {
        let producto = tx
            .query_row(
                "
                SELECT
                    id,
                    nombre,
                    COALESCE(tipo_producto, 'simple'),
                    inventario_item_id,
                    COALESCE(cantidad_descuento, 1),
                    COALESCE(unidad_descuento, 'unidad'),
                    COALESCE(precio_venta, 0)
                FROM productos_venta
                WHERE id = ?1
                  AND COALESCE(estado, 'activo') = 'activo'
                LIMIT 1
                ",
                params![item.producto_id],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<i64>>(3)?,
                        row.get::<_, f64>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, f64>(6)?,
                    ))
                },
            )
            .map_err(|_| {
                format!(
                    "No se encontró el producto vendido con ID {}.",
                    item.producto_id
                )
            })?;

        let (
            producto_id,
            producto_nombre,
            tipo_producto,
            inventario_item_id,
            cantidad_descuento,
            unidad_descuento,
            _precio_guardado,
        ) = producto;

        let descuento_item = redondear_2(item.descuento.unwrap_or(0.0));
        let subtotal_item = redondear_2((item.cantidad * item.precio_unitario) - descuento_item);

        tx.execute(
            "
            INSERT INTO ventas_detalle (
                venta_id,
                producto_id,
                producto_venta_id,
                nombre_producto,
                cantidad,
                precio_unitario,
                descuento,
                subtotal
            ) VALUES (
                ?1, ?2, ?2, ?3, ?4, ?5, ?6, ?7
            )
            ",
            params![
                venta_id,
                producto_id,
                producto_nombre,
                item.cantidad,
                item.precio_unitario,
                descuento_item,
                subtotal_item,
            ],
        )
        .map_err(|e| format!("Error registrando detalle de venta: {}", e))?;

        if tipo_producto.trim().to_lowercase() == "simple" {
            let inventario_id = inventario_item_id.ok_or_else(|| {
                format!(
                    "El producto simple '{}' no tiene inventario vinculado.",
                    producto_nombre
                )
            })?;

            let inventario = tx
                .query_row(
                    "
                    SELECT
                        nombre,
                        COALESCE(unidad, 'unidad'),
                        COALESCE(contenido_por_unidad, 1),
                        COALESCE(unidad_contenido, unidad_principal, 'unidad'),
                        COALESCE(stock_actual, 0)
                    FROM inventario_items
                    WHERE id = ?1
                      AND COALESCE(estado, 'activo') = 'activo'
                    LIMIT 1
                    ",
                    params![inventario_id],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, f64>(2)?,
                            row.get::<_, String>(3)?,
                            row.get::<_, f64>(4)?,
                        ))
                    },
                )
                .map_err(|_| {
                    format!(
                        "No se encontró el inventario vinculado al producto '{}'.",
                        producto_nombre
                    )
                })?;

            let (
                inventario_nombre,
                unidad_presentacion,
                contenido_por_unidad,
                unidad_contenido,
                stock_actual,
            ) = inventario;

            let cantidad_por_unidad_vendida = calcular_descuento_en_presentaciones(
                cantidad_descuento,
                &unidad_descuento,
                &unidad_presentacion,
                contenido_por_unidad,
                &unidad_contenido,
                &inventario_nombre,
            )?;

            let cantidad_total_descontar = redondear_2(cantidad_por_unidad_vendida * item.cantidad);

            if stock_actual + 0.0001 < cantidad_total_descontar {
                return Err(format!(
                    "Stock insuficiente de '{}'. Disponible: {} {}, requerido: {} {}.",
                    inventario_nombre,
                    redondear_2(stock_actual),
                    unidad_presentacion,
                    cantidad_total_descontar,
                    unidad_presentacion
                ));
            }

            tx.execute(
                "
                UPDATE inventario_items
                SET stock_actual = ROUND(COALESCE(stock_actual, 0) - ?1, 2),
                    fecha_actualizacion = CURRENT_TIMESTAMP
                WHERE id = ?2
                ",
                params![cantidad_total_descontar, inventario_id],
            )
            .map_err(|e| format!("Error descontando inventario: {}", e))?;

            tx.execute(
                "
                INSERT INTO inventario_movimientos (
                    inventario_item_id,
                    usuario_id,
                    tipo,
                    cantidad,
                    unidad,
                    motivo,
                    referencia_id,
                    fecha
                ) VALUES (
                    ?1, ?2, 'salida', ?3, ?4, ?5, ?6, CURRENT_TIMESTAMP
                )
                ",
                params![
                    inventario_id,
                    usuario_id,
                    cantidad_total_descontar,
                    unidad_presentacion,
                    format!("Venta de {}", producto_nombre),
                    venta_id,
                ],
            )
            .ok();
        } else {
            let receta_count: i64 = tx
                .query_row(
                    "
                    SELECT COUNT(*)
                    FROM productos_venta_receta
                    WHERE producto_venta_id = ?1
                      AND COALESCE(estado, 'activo') = 'activo'
                    ",
                    params![producto_id],
                    |row| row.get(0),
                )
                .map_err(|e| format!("Error verificando receta: {}", e))?;

            if receta_count == 0 {
                return Err(format!(
                    "El producto compuesto '{}' no tiene receta registrada.",
                    producto_nombre
                ));
            }

            let mut stmt_receta = tx
                .prepare(
                    "
                    SELECT
                        r.inventario_item_id,
                        COALESCE(r.cantidad, 0),
                        COALESCE(r.unidad, 'unidad'),
                        i.nombre,
                        COALESCE(i.unidad, 'unidad'),
                        COALESCE(i.contenido_por_unidad, 1),
                        COALESCE(i.unidad_contenido, i.unidad_principal, 'unidad'),
                        COALESCE(i.stock_actual, 0)
                    FROM productos_venta_receta r
                    INNER JOIN inventario_items i ON i.id = r.inventario_item_id
                    WHERE r.producto_venta_id = ?1
                      AND COALESCE(r.estado, 'activo') = 'activo'
                      AND COALESCE(i.estado, 'activo') = 'activo'
                    ORDER BY r.id ASC
                    ",
                )
                .map_err(|e| format!("Error preparando receta: {}", e))?;

            let receta_rows = stmt_receta
                .query_map(params![producto_id], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, f64>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, f64>(5)?,
                        row.get::<_, String>(6)?,
                        row.get::<_, f64>(7)?,
                    ))
                })
                .map_err(|e| format!("Error consultando receta: {}", e))?;

            let mut descuentos: Vec<(i64, String, f64, String)> = Vec::new();

            for receta in receta_rows {
                let (
                    inventario_id,
                    cantidad_receta,
                    unidad_receta,
                    inventario_nombre,
                    unidad_presentacion,
                    contenido_por_unidad,
                    unidad_contenido,
                    stock_actual,
                ) = receta.map_err(|e| format!("Error leyendo receta: {}", e))?;

                if cantidad_receta <= 0.0 {
                    return Err(format!(
                        "La receta de '{}' tiene una cantidad inválida para '{}'.",
                        producto_nombre, inventario_nombre
                    ));
                }

                let cantidad_por_producto = calcular_descuento_en_presentaciones(
                    cantidad_receta,
                    &unidad_receta,
                    &unidad_presentacion,
                    contenido_por_unidad,
                    &unidad_contenido,
                    &inventario_nombre,
                )?;

                let cantidad_total_descontar = redondear_2(cantidad_por_producto * item.cantidad);

                if stock_actual + 0.0001 < cantidad_total_descontar {
                    return Err(format!(
                        "Stock insuficiente de '{}'. Disponible: {} {}, requerido: {} {} para vender '{}'.",
                        inventario_nombre,
                        redondear_2(stock_actual),
                        unidad_presentacion,
                        cantidad_total_descontar,
                        unidad_presentacion,
                        producto_nombre
                    ));
                }

                descuentos.push((
                    inventario_id,
                    inventario_nombre,
                    cantidad_total_descontar,
                    unidad_presentacion,
                ));
            }

            drop(stmt_receta);

            for (inventario_id, inventario_nombre, cantidad_total_descontar, unidad_presentacion) in descuentos {
                tx.execute(
                    "
                    UPDATE inventario_items
                    SET stock_actual = ROUND(COALESCE(stock_actual, 0) - ?1, 2),
                        fecha_actualizacion = CURRENT_TIMESTAMP
                    WHERE id = ?2
                    ",
                    params![cantidad_total_descontar, inventario_id],
                )
                .map_err(|e| format!("Error descontando insumo de receta: {}", e))?;

                tx.execute(
                    "
                    INSERT INTO inventario_movimientos (
                        inventario_item_id,
                        usuario_id,
                        tipo,
                        cantidad,
                        unidad,
                        motivo,
                        referencia_id,
                        fecha
                    ) VALUES (
                        ?1, ?2, 'salida', ?3, ?4, ?5, ?6, CURRENT_TIMESTAMP
                    )
                    ",
                    params![
                        inventario_id,
                        usuario_id,
                        cantidad_total_descontar,
                        unidad_presentacion,
                        format!("Venta de {} - insumo {}", producto_nombre, inventario_nombre),
                        venta_id,
                    ],
                )
                .ok();
            }
        }
    }

    tx.commit()
        .map_err(|e| format!("Error finalizando venta: {}", e))?;

    Ok(VentaPosRespuesta {
        venta_id,
        mensaje: "Venta registrada correctamente. El inventario fue descontado.".to_string(),
    })
}
// =========================================================
// CATEGORÍAS Y UNIDADES
// =========================================================

#[derive(Debug, Serialize)]
pub struct Categoria {
    pub id: i64,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub estado: String,
}

#[derive(Debug, Serialize)]
pub struct Unidad {
    pub id: i64,
    pub nombre: String,
    pub abreviatura: String,
    pub tipo: String,
    pub estado: String,
}

fn asegurar_tablas_catalogos(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS categorias (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nombre TEXT NOT NULL,
            descripcion TEXT NOT NULL DEFAULT '',
            estado TEXT NOT NULL DEFAULT 'activo'
        );

        CREATE TABLE IF NOT EXISTS unidades (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nombre TEXT NOT NULL,
            abreviatura TEXT NOT NULL DEFAULT '',
            tipo TEXT NOT NULL DEFAULT 'Cantidad',
            estado TEXT NOT NULL DEFAULT 'activo'
        );

        CREATE TABLE IF NOT EXISTS conversiones_unidades (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            unidad_origen_id INTEGER NOT NULL,
            unidad_destino_id INTEGER NOT NULL,
            factor_conversion REAL NOT NULL,
            FOREIGN KEY (unidad_origen_id) REFERENCES unidades(id),
            FOREIGN KEY (unidad_destino_id) REFERENCES unidades(id)
        );

        CREATE UNIQUE INDEX IF NOT EXISTS idx_conversion_unidad_unique
        ON conversiones_unidades (unidad_origen_id, unidad_destino_id);
        ",
    )
    .map_err(|e| format!("Error creando tablas de categorías/unidades: {}", e))?;

    if !columna_existe(conn, "categorias", "descripcion")? {
        conn.execute(
            "ALTER TABLE categorias ADD COLUMN descripcion TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|e| format!("Error agregando descripcion a categorias: {}", e))?;
    }

    if !columna_existe(conn, "categorias", "estado")? {
        conn.execute(
            "ALTER TABLE categorias ADD COLUMN estado TEXT NOT NULL DEFAULT 'activo'",
            [],
        )
        .map_err(|e| format!("Error agregando estado a categorias: {}", e))?;
    }

    if !columna_existe(conn, "unidades", "abreviatura")? {
        conn.execute(
            "ALTER TABLE unidades ADD COLUMN abreviatura TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(|e| format!("Error agregando abreviatura a unidades: {}", e))?;
    }

    if !columna_existe(conn, "unidades", "tipo")? {
        conn.execute(
            "ALTER TABLE unidades ADD COLUMN tipo TEXT NOT NULL DEFAULT 'Cantidad'",
            [],
        )
        .map_err(|e| format!("Error agregando tipo a unidades: {}", e))?;
    }

    if !columna_existe(conn, "unidades", "estado")? {
        conn.execute(
            "ALTER TABLE unidades ADD COLUMN estado TEXT NOT NULL DEFAULT 'activo'",
            [],
        )
        .map_err(|e| format!("Error agregando estado a unidades: {}", e))?;
    }

    insertar_catalogos_iniciales(conn)?;

    Ok(())
}

fn insertar_categoria_si_no_existe(
    conn: &Connection,
    nombre: &str,
    descripcion: &str,
) -> Result<(), String> {
    let existe: Option<i64> = conn
        .query_row(
            "SELECT id FROM categorias WHERE LOWER(TRIM(nombre)) = LOWER(TRIM(?1)) LIMIT 1",
            params![nombre],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Error verificando categoría inicial: {}", e))?;

    if existe.is_none() {
        conn.execute(
            "INSERT INTO categorias (nombre, descripcion, estado) VALUES (?1, ?2, 'activo')",
            params![nombre, descripcion],
        )
        .map_err(|e| format!("Error insertando categoría inicial: {}", e))?;
    }

    Ok(())
}

fn insertar_unidad_si_no_existe(
    conn: &Connection,
    nombre: &str,
    abreviatura: &str,
    tipo: &str,
) -> Result<(), String> {
    let existe: Option<i64> = conn
        .query_row(
            "SELECT id FROM unidades WHERE LOWER(TRIM(nombre)) = LOWER(TRIM(?1)) LIMIT 1",
            params![nombre],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Error verificando unidad inicial: {}", e))?;

    if existe.is_none() {
        conn.execute(
            "INSERT INTO unidades (nombre, abreviatura, tipo, estado) VALUES (?1, ?2, ?3, 'activo')",
            params![nombre, abreviatura, tipo],
        )
        .map_err(|e| format!("Error insertando unidad inicial: {}", e))?;
    }

    Ok(())
}

fn obtener_id_unidad(conn: &Connection, nombre: &str) -> Result<Option<i64>, String> {
    conn.query_row(
        "SELECT id FROM unidades WHERE LOWER(TRIM(nombre)) = LOWER(TRIM(?1)) LIMIT 1",
        params![nombre],
        |row| row.get(0),
    )
    .optional()
    .map_err(|e| format!("Error obteniendo unidad {}: {}", nombre, e))
}

fn insertar_conversion_si_no_existe(
    conn: &Connection,
    origen: &str,
    destino: &str,
    factor: f64,
) -> Result<(), String> {
    let Some(origen_id) = obtener_id_unidad(conn, origen)? else {
        return Ok(());
    };

    let Some(destino_id) = obtener_id_unidad(conn, destino)? else {
        return Ok(());
    };

    conn.execute(
        "
        INSERT INTO conversiones_unidades (
            unidad_origen_id,
            unidad_destino_id,
            factor_conversion
        ) VALUES (?1, ?2, ?3)
        ON CONFLICT(unidad_origen_id, unidad_destino_id) DO NOTHING
        ",
        params![origen_id, destino_id, factor],
    )
    .map_err(|e| format!("Error insertando conversión inicial: {}", e))?;

    Ok(())
}

fn insertar_catalogos_iniciales(conn: &Connection) -> Result<(), String> {
    insertar_categoria_si_no_existe(conn, "Ropa", "Prendas de vestir y accesorios")?;
    insertar_categoria_si_no_existe(conn, "Bebidas", "Productos líquidos para consumo")?;
    insertar_categoria_si_no_existe(conn, "Suplementos", "Productos suplementarios")?;
    insertar_categoria_si_no_existe(conn, "Accesorios", "Artículos complementarios")?;
    insertar_categoria_si_no_existe(conn, "Comida rápida", "Productos preparados para venta rápida")?;
    insertar_categoria_si_no_existe(conn, "Limpieza", "Productos de limpieza")?;
    insertar_categoria_si_no_existe(conn, "Ferretería", "Productos de ferretería")?;

  insertar_unidad_si_no_existe(conn, "Unidad", "unid", "Cantidad")?;
insertar_unidad_si_no_existe(conn, "Bolsa", "bolsa", "Cantidad")?;
insertar_unidad_si_no_existe(conn, "Caja", "caja", "Cantidad")?;
insertar_unidad_si_no_existe(conn, "Paquete", "paq", "Cantidad")?;
insertar_unidad_si_no_existe(conn, "Botella", "bot", "Cantidad")?;
insertar_unidad_si_no_existe(conn, "Bidón", "bidon", "Cantidad")?;
insertar_unidad_si_no_existe(conn, "Porción", "porc", "Cantidad")?;
    insertar_unidad_si_no_existe(conn, "Kilogramo", "kg", "Peso")?;
    insertar_unidad_si_no_existe(conn, "Gramo", "g", "Peso")?;
    insertar_unidad_si_no_existe(conn, "Miligramo", "mg", "Peso")?;
    insertar_unidad_si_no_existe(conn, "Litro", "L", "Volumen")?;
    insertar_unidad_si_no_existe(conn, "Mililitro", "ml", "Volumen")?;

    insertar_conversion_si_no_existe(conn, "Kilogramo", "Gramo", 1000.0)?;
    insertar_conversion_si_no_existe(conn, "Gramo", "Miligramo", 1000.0)?;
    insertar_conversion_si_no_existe(conn, "Litro", "Mililitro", 1000.0)?;

    Ok(())
}

#[tauri::command]
pub fn listar_categorias(app: AppHandle) -> Result<Vec<Categoria>, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_catalogos(&conn)?;

    let mut stmt = conn
        .prepare(
            "
            SELECT id, nombre, COALESCE(descripcion, ''), COALESCE(estado, 'activo')
            FROM categorias
            ORDER BY
                CASE WHEN estado = 'activo' THEN 0 ELSE 1 END,
                nombre COLLATE NOCASE ASC
            ",
        )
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
pub fn crear_categoria(
    app: AppHandle,
    nombre: String,
    descripcion: Option<String>,
) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_catalogos(&conn)?;

    let nombre_limpio = nombre.trim().to_string();

    if nombre_limpio.is_empty() {
        return Err("El nombre de la categoría es obligatorio.".to_string());
    }

    let existe: Option<i64> = conn
        .query_row(
            "SELECT id FROM categorias WHERE LOWER(TRIM(nombre)) = LOWER(TRIM(?1)) LIMIT 1",
            params![nombre_limpio],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Error validando categoría duplicada: {}", e))?;

    if existe.is_some() {
        return Err("Ya existe una categoría con ese nombre.".to_string());
    }

    conn.execute(
        "INSERT INTO categorias (nombre, descripcion, estado) VALUES (?1, ?2, 'activo')",
        params![nombre_limpio, descripcion.unwrap_or_default().trim().to_string()],
    )
    .map_err(|e| format!("Error creando categoría: {}", e))?;

    Ok("Categoría creada correctamente.".to_string())
}

#[tauri::command]
pub fn actualizar_categoria(
    app: AppHandle,
    id: i64,
    nombre: String,
    descripcion: Option<String>,
) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_catalogos(&conn)?;

    let nombre_limpio = nombre.trim().to_string();

    if nombre_limpio.is_empty() {
        return Err("El nombre de la categoría es obligatorio.".to_string());
    }

    let existe: Option<i64> = conn
        .query_row(
            "SELECT id FROM categorias WHERE LOWER(TRIM(nombre)) = LOWER(TRIM(?1)) AND id != ?2 LIMIT 1",
            params![nombre_limpio, id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Error validando categoría duplicada: {}", e))?;

    if existe.is_some() {
        return Err("Ya existe otra categoría con ese nombre.".to_string());
    }

    conn.execute(
        "UPDATE categorias SET nombre = ?1, descripcion = ?2 WHERE id = ?3",
        params![nombre_limpio, descripcion.unwrap_or_default().trim().to_string(), id],
    )
    .map_err(|e| format!("Error actualizando categoría: {}", e))?;

    Ok("Categoría actualizada correctamente.".to_string())
}

#[tauri::command]
pub fn desactivar_categoria(app: AppHandle, id: i64) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_catalogos(&conn)?;

    conn.execute(
        "UPDATE categorias SET estado = 'inactivo' WHERE id = ?1",
        params![id],
    )
    .map_err(|e| format!("Error desactivando categoría: {}", e))?;

    Ok("Categoría desactivada correctamente.".to_string())
}

#[tauri::command]
pub fn listar_unidades(app: AppHandle) -> Result<Vec<Unidad>, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_catalogos(&conn)?;

    let mut stmt = conn
        .prepare(
            "
            SELECT id, nombre, COALESCE(abreviatura, ''), COALESCE(tipo, 'Cantidad'), COALESCE(estado, 'activo')
            FROM unidades
            ORDER BY
                CASE WHEN estado = 'activo' THEN 0 ELSE 1 END,
                CASE tipo
                    WHEN 'Cantidad' THEN 1
                    WHEN 'Peso' THEN 2
                    WHEN 'Volumen' THEN 3
                    ELSE 4
                END,
                nombre COLLATE NOCASE ASC
            ",
        )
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
pub fn crear_unidad(
    app: AppHandle,
    nombre: String,
    abreviatura: String,
    tipo: String,
) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_catalogos(&conn)?;

    let nombre_limpio = nombre.trim().to_string();
    let abreviatura_limpia = abreviatura.trim().to_string();
    let tipo_limpio = tipo.trim().to_string();

    if nombre_limpio.is_empty() {
        return Err("El nombre de la unidad es obligatorio.".to_string());
    }

    if abreviatura_limpia.is_empty() {
        return Err("La abreviatura de la unidad es obligatoria.".to_string());
    }

    if !["Cantidad", "Peso", "Volumen"].contains(&tipo_limpio.as_str()) {
        return Err("El tipo de unidad debe ser Cantidad, Peso o Volumen.".to_string());
    }

    let existe: Option<i64> = conn
        .query_row(
            "SELECT id FROM unidades WHERE LOWER(TRIM(nombre)) = LOWER(TRIM(?1)) LIMIT 1",
            params![nombre_limpio],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Error validando unidad duplicada: {}", e))?;

    if existe.is_some() {
        return Err("Ya existe una unidad con ese nombre.".to_string());
    }

    conn.execute(
        "INSERT INTO unidades (nombre, abreviatura, tipo, estado) VALUES (?1, ?2, ?3, 'activo')",
        params![nombre_limpio, abreviatura_limpia, tipo_limpio],
    )
    .map_err(|e| format!("Error creando unidad: {}", e))?;

    Ok("Unidad creada correctamente.".to_string())
}

#[tauri::command]
pub fn actualizar_unidad(
    app: AppHandle,
    id: i64,
    nombre: String,
    abreviatura: String,
    tipo: String,
) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_catalogos(&conn)?;

    let nombre_limpio = nombre.trim().to_string();
    let abreviatura_limpia = abreviatura.trim().to_string();
    let tipo_limpio = tipo.trim().to_string();

    if nombre_limpio.is_empty() {
        return Err("El nombre de la unidad es obligatorio.".to_string());
    }

    if abreviatura_limpia.is_empty() {
        return Err("La abreviatura de la unidad es obligatoria.".to_string());
    }

    if !["Cantidad", "Peso", "Volumen"].contains(&tipo_limpio.as_str()) {
        return Err("El tipo de unidad debe ser Cantidad, Peso o Volumen.".to_string());
    }

    let existe: Option<i64> = conn
        .query_row(
            "SELECT id FROM unidades WHERE LOWER(TRIM(nombre)) = LOWER(TRIM(?1)) AND id != ?2 LIMIT 1",
            params![nombre_limpio, id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Error validando unidad duplicada: {}", e))?;

    if existe.is_some() {
        return Err("Ya existe otra unidad con ese nombre.".to_string());
    }

    conn.execute(
        "
        UPDATE unidades
        SET nombre = ?1,
            abreviatura = ?2,
            tipo = ?3
        WHERE id = ?4
        ",
        params![nombre_limpio, abreviatura_limpia, tipo_limpio, id],
    )
    .map_err(|e| format!("Error actualizando unidad: {}", e))?;

    Ok("Unidad actualizada correctamente.".to_string())
}

#[tauri::command]
pub fn desactivar_unidad(app: AppHandle, id: i64) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_catalogos(&conn)?;

    conn.execute("UPDATE unidades SET estado = 'inactivo' WHERE id = ?1", params![id])
        .map_err(|e| format!("Error desactivando unidad: {}", e))?;

    Ok("Unidad desactivada correctamente.".to_string())
}

// =========================================================
// CONVERSIONES / TRANSFORMACIONES DE UNIDADES
// =========================================================

#[derive(Debug, Serialize)]
pub struct ConversionUnidad {
    pub id: i64,
    pub unidad_origen_id: i64,
    pub unidad_origen_nombre: String,
    pub unidad_origen_abreviatura: String,
    pub unidad_destino_id: i64,
    pub unidad_destino_nombre: String,
    pub unidad_destino_abreviatura: String,
    pub factor_conversion: f64,
}

#[derive(Debug, Deserialize)]
pub struct NuevaConversionUnidad {
    pub id: Option<i64>,
    pub unidad_origen_id: i64,
    pub unidad_destino_id: i64,
    pub factor_conversion: f64,
}

#[tauri::command]
pub fn listar_conversiones_unidades(app: AppHandle) -> Result<Vec<ConversionUnidad>, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_catalogos(&conn)?;

    let mut stmt = conn
        .prepare(
            "
            SELECT
                cu.id,
                cu.unidad_origen_id,
                uo.nombre,
                uo.abreviatura,
                cu.unidad_destino_id,
                ud.nombre,
                ud.abreviatura,
                cu.factor_conversion
            FROM conversiones_unidades cu
            INNER JOIN unidades uo ON uo.id = cu.unidad_origen_id
            INNER JOIN unidades ud ON ud.id = cu.unidad_destino_id
            ORDER BY cu.id DESC
            ",
        )
        .map_err(|e| format!("Error preparando conversiones: {}", e))?;

    let rows = stmt
        .query_map([], |row| {
            Ok(ConversionUnidad {
                id: row.get(0)?,
                unidad_origen_id: row.get(1)?,
                unidad_origen_nombre: row.get(2)?,
                unidad_origen_abreviatura: row.get(3)?,
                unidad_destino_id: row.get(4)?,
                unidad_destino_nombre: row.get(5)?,
                unidad_destino_abreviatura: row.get(6)?,
                factor_conversion: row.get(7)?,
            })
        })
        .map_err(|e| format!("Error consultando conversiones: {}", e))?;

    let mut conversiones = Vec::new();

    for row in rows {
        conversiones.push(row.map_err(|e| format!("Error leyendo conversión: {}", e))?);
    }

    Ok(conversiones)
}

#[tauri::command]
pub fn guardar_conversion_unidad(
    app: AppHandle,
    conversion: NuevaConversionUnidad,
) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_catalogos(&conn)?;

    if conversion.unidad_origen_id == conversion.unidad_destino_id {
        return Err("La unidad origen y destino no pueden ser iguales.".to_string());
    }

    if conversion.factor_conversion <= 0.0 {
        return Err("El factor de conversión debe ser mayor a cero.".to_string());
    }

    let tipo_origen: String = conn
        .query_row(
            "SELECT tipo FROM unidades WHERE id = ?1",
            params![conversion.unidad_origen_id],
            |row| row.get(0),
        )
        .map_err(|_| "La unidad origen no existe.".to_string())?;

    let tipo_destino: String = conn
        .query_row(
            "SELECT tipo FROM unidades WHERE id = ?1",
            params![conversion.unidad_destino_id],
            |row| row.get(0),
        )
        .map_err(|_| "La unidad destino no existe.".to_string())?;

    if tipo_origen != tipo_destino {
        return Err(
            "Solo puedes transformar unidades del mismo tipo: Cantidad con Cantidad, Peso con Peso o Volumen con Volumen."
                .to_string(),
        );
    }

    match conversion.id {
        Some(id) => {
            conn.execute(
                "
                UPDATE conversiones_unidades
                SET unidad_origen_id = ?1,
                    unidad_destino_id = ?2,
                    factor_conversion = ?3
                WHERE id = ?4
                ",
                params![
                    conversion.unidad_origen_id,
                    conversion.unidad_destino_id,
                    conversion.factor_conversion,
                    id
                ],
            )
            .map_err(|e| format!("Error actualizando transformación: {}", e))?;

            Ok("Transformación actualizada correctamente.".to_string())
        }
        None => {
            conn.execute(
                "
                INSERT INTO conversiones_unidades (
                    unidad_origen_id,
                    unidad_destino_id,
                    factor_conversion
                ) VALUES (?1, ?2, ?3)
                ON CONFLICT(unidad_origen_id, unidad_destino_id) DO UPDATE SET
                    factor_conversion = excluded.factor_conversion
                ",
                params![
                    conversion.unidad_origen_id,
                    conversion.unidad_destino_id,
                    conversion.factor_conversion
                ],
            )
            .map_err(|e| format!("Error guardando transformación: {}", e))?;

            Ok("Transformación guardada correctamente.".to_string())
        }
    }
}

#[tauri::command]
pub fn eliminar_conversion_unidad(app: AppHandle, id: i64) -> Result<String, String> {
    let conn = get_connection(&app)?;
    asegurar_tablas_catalogos(&conn)?;

    conn.execute("DELETE FROM conversiones_unidades WHERE id = ?1", params![id])
        .map_err(|e| format!("Error eliminando transformación: {}", e))?;

    Ok("Transformación eliminada correctamente.".to_string())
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

    conn.execute("UPDATE productos SET estado = 'inactivo' WHERE id = ?1", params![id])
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
