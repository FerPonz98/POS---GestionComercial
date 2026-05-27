mod database;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            database::init_db(app.handle())
                .map_err(|e| Box::<dyn std::error::Error>::from(e))?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Prueba de conexión
            database::probar_db,

            // Configuración del negocio
            database::obtener_configuracion_negocio,
            database::guardar_configuracion_negocio,

            // Usuarios / roles / permisos / sesión
            database::obtener_usuario_actual,
            database::login_usuario,
            database::listar_roles,
            database::listar_usuarios,
            database::guardar_usuario,
            database::desactivar_usuario,
            database::eliminar_usuario,
            database::listar_permisos_rol,
            database::guardar_permisos_rol,

            // Inventario base
            database::listar_inventario_items,
            database::guardar_inventario_item,
            database::desactivar_inventario_item,

            // Categorías
            database::listar_categorias,
            database::crear_categoria,
            database::actualizar_categoria,
            database::desactivar_categoria,

            // Unidades
            database::listar_unidades,
            database::crear_unidad,

            // Productos
            database::listar_productos,
            database::crear_producto,
            database::desactivar_producto,

            // Productos compuestos / recetas
            database::listar_receta_producto,
            database::agregar_insumo_receta,
            database::eliminar_insumo_receta,

            // Clientes
            database::listar_clientes,
            database::crear_cliente,

            // Proveedores
            database::listar_proveedores,
            database::crear_proveedor,

            // Métodos de pago
            database::listar_metodos_pago,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}