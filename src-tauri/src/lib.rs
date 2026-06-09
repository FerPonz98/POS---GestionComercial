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
            database::probar_db,

            database::obtener_configuracion_negocio,
            database::guardar_configuracion_negocio,

            database::obtener_usuario_actual,
            database::login_usuario,
            database::listar_roles,
            database::listar_usuarios,
            database::guardar_usuario,
            database::desactivar_usuario,
            database::eliminar_usuario,
            database::listar_permisos_rol,
            database::guardar_permisos_rol,

            database::listar_inventario_items,
            database::guardar_inventario_item,
            database::desactivar_inventario_item,

            database::listar_compras_inventario_item,
            database::registrar_compra_inventario,
            database::actualizar_compra_inventario,
            database::eliminar_compra_inventario,

            database::listar_categorias,
            database::crear_categoria,
            database::actualizar_categoria,
            database::desactivar_categoria,

            database::listar_unidades,
            database::crear_unidad,
            database::actualizar_unidad,
            database::desactivar_unidad,

            database::listar_conversiones_unidades,
            database::guardar_conversion_unidad,
            database::eliminar_conversion_unidad,

            database::listar_productos,
            database::crear_producto,
            database::desactivar_producto,

            database::listar_receta_producto,
            database::agregar_insumo_receta,
            database::eliminar_insumo_receta,

            database::listar_productos_venta,
            database::guardar_producto_venta,
            database::desactivar_producto_venta,
            database::listar_receta_producto_venta,
            database::guardar_receta_producto_venta,
            database::eliminar_receta_producto_venta,

            database::crear_venta,

            database::listar_clientes,
            database::crear_cliente,

            database::listar_proveedores,
            database::crear_proveedor,

            database::listar_metodos_pago,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}