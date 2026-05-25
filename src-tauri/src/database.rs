use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::fs;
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

    let schema = include_str!("../../database/schema.sql");

    conn.execute_batch(schema)
        .map_err(|e| format!("Error ejecutando schema.sql: {}", e))?;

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
#[derive(Debug, Serialize)]
pub struct ConfiguracionNegocio {
    pub id: i64,
    pub nombre_negocio: String,
    pub direccion: Option<String>,
    pub telefono: Option<String>,
    pub correo: Option<String>,
    pub logo: Option<String>,
    pub moneda: String,
    pub impuesto: f64,
    pub qr_activo: i64,
}

#[derive(Debug, Deserialize)]
pub struct NuevaConfiguracionNegocio {
    pub nombre_negocio: String,
    pub direccion: Option<String>,
    pub telefono: Option<String>,
    pub correo: Option<String>,
    pub moneda: String,
    pub impuesto: f64,
}

#[tauri::command]
pub fn obtener_configuracion_negocio(app: AppHandle) -> Result<ConfiguracionNegocio, String> {
    let conn = get_connection(&app)?;

    let mut stmt = conn
        .prepare(
            "SELECT id, nombre_negocio, direccion, telefono, correo, logo, moneda, impuesto, qr_activo
             FROM configuracion_negocio
             WHERE id = 1",
        )
        .map_err(|e| format!("Error preparando consulta: {}", e))?;

    let config = stmt
        .query_row([], |row| {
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
            })
        })
        .map_err(|e| format!("Error obteniendo configuración: {}", e))?;

    Ok(config)
}

#[tauri::command]
pub fn guardar_configuracion_negocio(
    app: AppHandle,
    config: NuevaConfiguracionNegocio,
) -> Result<String, String> {
    let conn = get_connection(&app)?;

    if config.nombre_negocio.trim().is_empty() {
        return Err("El nombre del negocio es obligatorio".to_string());
    }

    conn.execute(
        "UPDATE configuracion_negocio
         SET nombre_negocio = ?1,
             direccion = ?2,
             telefono = ?3,
             correo = ?4,
             moneda = ?5,
             impuesto = ?6,
             fecha_actualizacion = CURRENT_TIMESTAMP
         WHERE id = 1",
        params![
            config.nombre_negocio.trim(),
            config.direccion,
            config.telefono,
            config.correo,
            config.moneda,
            config.impuesto
        ],
    )
    .map_err(|e| format!("Error guardando configuración: {}", e))?;

    Ok("Configuración del negocio guardada correctamente".to_string())
}