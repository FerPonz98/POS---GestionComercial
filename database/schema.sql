PRAGMA foreign_keys = ON;

-- =========================================================
-- BASE DE DATOS: Sistema de Gestión Comercial
-- Motor: SQLite
-- Archivo: gestion_comercial.db
-- =========================================================

-- =========================================================
-- 1. ROLES, USUARIOS Y PERMISOS
-- =========================================================

CREATE TABLE IF NOT EXISTS roles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL UNIQUE,
    descripcion TEXT NOT NULL DEFAULT '',
    fecha_creacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS usuarios (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL,
    usuario TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL DEFAULT '',
    rol_id INTEGER NOT NULL DEFAULT 1,
    estado TEXT NOT NULL DEFAULT 'activo',

    correo TEXT,
    telefono TEXT,
    documento TEXT,
    cargo TEXT,
    observaciones TEXT,
    fecha_expiracion TEXT,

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

-- =========================================================
-- 2. CATEGORÍAS, UNIDADES Y CONVERSIONES
-- =========================================================

CREATE TABLE IF NOT EXISTS categorias (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL UNIQUE,
    descripcion TEXT,
    estado TEXT NOT NULL DEFAULT 'activo',
    fecha_creacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS unidades (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL,
    abreviatura TEXT NOT NULL UNIQUE,
    tipo TEXT NOT NULL DEFAULT 'Cantidad',
    estado TEXT NOT NULL DEFAULT 'activo',
    fecha_creacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS conversiones_unidades (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    unidad_origen_id INTEGER NOT NULL,
    unidad_destino_id INTEGER NOT NULL,
    factor_conversion REAL NOT NULL,
    FOREIGN KEY (unidad_origen_id) REFERENCES unidades(id),
    FOREIGN KEY (unidad_destino_id) REFERENCES unidades(id)
);

-- =========================================================
-- 3. PRODUCTOS Y RECETAS
-- =========================================================

CREATE TABLE IF NOT EXISTS productos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL,
    descripcion TEXT,
    codigo_barras TEXT UNIQUE,
    categoria_id INTEGER,
    unidad_id INTEGER NOT NULL,
    precio_compra REAL NOT NULL DEFAULT 0,
    precio_venta REAL NOT NULL DEFAULT 0,
    stock_actual REAL NOT NULL DEFAULT 0,
    stock_minimo REAL NOT NULL DEFAULT 0,
    imagen TEXT,
    tipo_producto TEXT NOT NULL DEFAULT 'simple',
    controla_stock INTEGER NOT NULL DEFAULT 1,
    estado TEXT NOT NULL DEFAULT 'activo',
    fecha_creacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    fecha_actualizacion TEXT,
    FOREIGN KEY (categoria_id) REFERENCES categorias(id),
    FOREIGN KEY (unidad_id) REFERENCES unidades(id)
);

CREATE TABLE IF NOT EXISTS producto_recetas (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    producto_final_id INTEGER NOT NULL,
    insumo_id INTEGER NOT NULL,
    cantidad REAL NOT NULL,
    unidad_id INTEGER NOT NULL,
    FOREIGN KEY (producto_final_id) REFERENCES productos(id),
    FOREIGN KEY (insumo_id) REFERENCES productos(id),
    FOREIGN KEY (unidad_id) REFERENCES unidades(id)
);

-- =========================================================
-- 4. CLIENTES Y PROVEEDORES
-- =========================================================

CREATE TABLE IF NOT EXISTS clientes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL,
    telefono TEXT,
    direccion TEXT,
    documento TEXT,
    correo TEXT,
    observaciones TEXT,
    estado TEXT NOT NULL DEFAULT 'activo',
    fecha_creacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS proveedores (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL,
    telefono TEXT,
    direccion TEXT,
    correo TEXT,
    observaciones TEXT,
    estado TEXT NOT NULL DEFAULT 'activo',
    fecha_creacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- =========================================================
-- 5. MÉTODOS DE PAGO Y VENTAS
-- =========================================================

CREATE TABLE IF NOT EXISTS metodos_pago (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL UNIQUE,
    estado TEXT NOT NULL DEFAULT 'activo',
    fecha_creacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS ventas (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    fecha TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    usuario_id INTEGER NOT NULL,
    cliente_id INTEGER,
    subtotal REAL NOT NULL DEFAULT 0,
    descuento_total REAL NOT NULL DEFAULT 0,
    total REAL NOT NULL DEFAULT 0,
    metodo_pago_id INTEGER NOT NULL,
    estado TEXT NOT NULL DEFAULT 'completada',
    observacion TEXT,
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id),
    FOREIGN KEY (cliente_id) REFERENCES clientes(id),
    FOREIGN KEY (metodo_pago_id) REFERENCES metodos_pago(id)
);

CREATE TABLE IF NOT EXISTS detalle_ventas (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    venta_id INTEGER NOT NULL,
    producto_id INTEGER NOT NULL,
    cantidad REAL NOT NULL,
    precio_unitario REAL NOT NULL,
    descuento REAL NOT NULL DEFAULT 0,
    subtotal REAL NOT NULL,
    FOREIGN KEY (venta_id) REFERENCES ventas(id),
    FOREIGN KEY (producto_id) REFERENCES productos(id)
);

-- =========================================================
-- 6. CAJA
-- =========================================================

CREATE TABLE IF NOT EXISTS caja (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    usuario_id INTEGER NOT NULL,
    fecha_apertura TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    monto_inicial REAL NOT NULL DEFAULT 0,
    fecha_cierre TEXT,
    monto_final REAL,
    diferencia REAL,
    estado TEXT NOT NULL DEFAULT 'abierta',
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id)
);

CREATE TABLE IF NOT EXISTS movimientos_caja (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    caja_id INTEGER NOT NULL,
    tipo TEXT NOT NULL,
    monto REAL NOT NULL,
    descripcion TEXT,
    usuario_id INTEGER NOT NULL,
    fecha TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (caja_id) REFERENCES caja(id),
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id)
);

-- =========================================================
-- 7. INVENTARIO
-- =========================================================

CREATE TABLE IF NOT EXISTS inventario_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL,
    descripcion TEXT,
    codigo TEXT,
    codigo_barras TEXT,
    categoria TEXT,

    -- Unidad principal/base del stock.
    -- Ejemplo: unidad, ml, L, kg, g.
    unidad TEXT NOT NULL DEFAULT 'unidad',

    -- Campos antiguos mantenidos por compatibilidad.
    -- La nueva lógica usa inventario_compras para registrar compras.
    cantidad_compra REAL NOT NULL DEFAULT 0,
    unidad_compra TEXT NOT NULL DEFAULT 'unidad',
    contenido_por_unidad REAL NOT NULL DEFAULT 1,
    unidad_contenido TEXT NOT NULL DEFAULT 'unidad',
    unidad_principal TEXT NOT NULL DEFAULT 'unidad',
    costo_compra REAL NOT NULL DEFAULT 0,

    -- Stock acumulado. Se aumenta al registrar compras.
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

    -- Ejemplo: compré 10 botellas.
    cantidad_compra REAL NOT NULL DEFAULT 0,
    unidad_compra TEXT NOT NULL DEFAULT 'unidad',

    -- Ejemplo: cada botella contiene 2 L o 2000 ml.
    contenido_por_unidad REAL NOT NULL DEFAULT 1,
    unidad_contenido TEXT NOT NULL DEFAULT 'unidad',

    -- Costo total de esta compra. Puede variar en cada compra.
    costo_compra REAL NOT NULL DEFAULT 0,

    -- cantidad_compra * contenido_por_unidad.
    stock_agregado REAL NOT NULL DEFAULT 0,

    fecha_compra TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    observacion TEXT,
    estado TEXT NOT NULL DEFAULT 'activo',
    fecha_creacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,

    FOREIGN KEY (inventario_item_id) REFERENCES inventario_items(id)
);

CREATE TABLE IF NOT EXISTS inventario_movimientos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    producto_id INTEGER NOT NULL,
    tipo_movimiento TEXT NOT NULL,
    cantidad REAL NOT NULL,
    unidad_id INTEGER NOT NULL,
    motivo TEXT,
    usuario_id INTEGER NOT NULL,
    fecha TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (producto_id) REFERENCES productos(id),
    FOREIGN KEY (unidad_id) REFERENCES unidades(id),
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id)
);

-- =========================================================
-- 8. COMPRAS
-- =========================================================

CREATE TABLE IF NOT EXISTS compras (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    proveedor_id INTEGER NOT NULL,
    fecha TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    total REAL NOT NULL DEFAULT 0,
    usuario_id INTEGER NOT NULL,
    estado TEXT NOT NULL DEFAULT 'registrada',
    FOREIGN KEY (proveedor_id) REFERENCES proveedores(id),
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id)
);

CREATE TABLE IF NOT EXISTS detalle_compra (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    compra_id INTEGER NOT NULL,
    producto_id INTEGER NOT NULL,
    cantidad REAL NOT NULL,
    unidad_id INTEGER NOT NULL,
    costo_unitario REAL NOT NULL,
    subtotal REAL NOT NULL,
    FOREIGN KEY (compra_id) REFERENCES compras(id),
    FOREIGN KEY (producto_id) REFERENCES productos(id),
    FOREIGN KEY (unidad_id) REFERENCES unidades(id)
);

-- =========================================================
-- 9. CONFIGURACIÓN DEL NEGOCIO
-- =========================================================

CREATE TABLE IF NOT EXISTS configuracion_negocio (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre_negocio TEXT NOT NULL DEFAULT 'Mi Negocio',
    direccion TEXT,
    telefono TEXT,
    correo TEXT,
    logo TEXT,
    moneda TEXT NOT NULL DEFAULT 'Bs',
    impuesto REAL NOT NULL DEFAULT 0,
    qr_activo INTEGER NOT NULL DEFAULT 0,

    color_principal TEXT NOT NULL DEFAULT '#2563eb',
    color_secundario TEXT NOT NULL DEFAULT '#1e293b',
    color_texto TEXT NOT NULL DEFAULT '#ffffff',
    color_menu_item TEXT NOT NULL DEFAULT '#1e293b',
    modo_tema TEXT NOT NULL DEFAULT 'claro',

    fecha_actualizacion TEXT
);

-- =========================================================
-- 10. QR Y COMPROBANTES
-- =========================================================

CREATE TABLE IF NOT EXISTS pagos_qr (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    titular TEXT NOT NULL,
    banco TEXT,
    tipo_qr TEXT,
    imagen_qr TEXT NOT NULL,
    estado TEXT NOT NULL DEFAULT 'activo',
    fecha_registro TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS comprobantes_qr (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    venta_id INTEGER NOT NULL,
    usuario_id INTEGER NOT NULL,
    imagen TEXT NOT NULL,
    observacion TEXT,
    fecha TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (venta_id) REFERENCES ventas(id),
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id)
);

-- =========================================================
-- 11. ARCHIVOS MULTIMEDIA
-- =========================================================

CREATE TABLE IF NOT EXISTS archivos_multimedia (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tipo_archivo TEXT NOT NULL,
    entidad_tipo TEXT NOT NULL,
    entidad_id INTEGER,
    ruta_archivo TEXT NOT NULL,
    nombre_archivo TEXT NOT NULL,
    extension TEXT NOT NULL,
    peso_kb REAL,
    fecha_registro TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- =========================================================
-- 12. BACKUPS
-- =========================================================

CREATE TABLE IF NOT EXISTS backups (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tipo_backup TEXT NOT NULL,
    ruta_archivo TEXT NOT NULL,
    peso_mb REAL,
    fecha_creacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    usuario_id INTEGER,
    observacion TEXT,
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id)
);

-- =========================================================
-- 13. LOGS Y AUDITORÍA
-- =========================================================

CREATE TABLE IF NOT EXISTS logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    usuario_id INTEGER,
    accion TEXT NOT NULL,
    modulo TEXT NOT NULL,
    descripcion TEXT NOT NULL DEFAULT '',
    fecha TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (usuario_id) REFERENCES usuarios(id)
);

-- =========================================================
-- 14. LICENCIAS
-- =========================================================

CREATE TABLE IF NOT EXISTS licencias (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    hardware_id TEXT NOT NULL,
    licencia_hash TEXT NOT NULL,
    estado TEXT NOT NULL DEFAULT 'activa',
    fecha_activacion TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

-- =========================================================
-- 15. DATOS INICIALES
-- =========================================================

INSERT OR IGNORE INTO roles (id, nombre, descripcion) VALUES
(1, 'Administrador', 'Acceso total al sistema'),
(2, 'Cajero', 'Acceso a ventas y caja'),
(3, 'Inventario', 'Acceso a productos e inventario'),
(4, 'Supervisor', 'Acceso a reportes y supervisión');

INSERT OR IGNORE INTO unidades (id, nombre, abreviatura, tipo) VALUES
(1, 'Unidad', 'unid', 'Cantidad'),
(2, 'Bolsa', 'bolsa', 'Cantidad'),
(3, 'Caja', 'caja', 'Cantidad'),
(4, 'Paquete', 'paq', 'Cantidad'),
(5, 'Botella', 'bot', 'Cantidad'),
(6, 'Bidón', 'bidon', 'Cantidad'),
(7, 'Porción', 'porc', 'Cantidad'),
(8, 'Kilogramo', 'kg', 'Peso'),
(9, 'Gramo', 'g', 'Peso'),
(10, 'Miligramo', 'mg', 'Peso'),
(11, 'Litro', 'L', 'Volumen'),
(12, 'Mililitro', 'ml', 'Volumen');

INSERT OR IGNORE INTO conversiones_unidades
(id, unidad_origen_id, unidad_destino_id, factor_conversion) VALUES
(1, 8, 9, 1000),
(2, 9, 10, 1000),
(3, 11, 12, 1000);

INSERT OR IGNORE INTO metodos_pago (id, nombre, estado) VALUES
(1, 'Efectivo', 'activo'),
(2, 'QR', 'activo'),
(3, 'Transferencia', 'activo'),
(4, 'Tarjeta', 'activo');

INSERT OR IGNORE INTO categorias (id, nombre, descripcion, estado) VALUES
(1, 'General', 'Categoría general por defecto', 'activo'),
(2, 'Bebidas', 'Productos líquidos o preparados', 'activo'),
(3, 'Comida', 'Productos de comida o restaurante', 'activo'),
(4, 'Suplementos', 'Productos de suplementación', 'activo'),
(5, 'Ropa', 'Prendas de vestir', 'activo');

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
    0,
    '#2563eb',
    '#1e293b',
    '#ffffff',
    '#1e293b',
    'claro'
);

-- =========================================================
-- 16. ÍNDICES PARA MEJOR RENDIMIENTO
-- =========================================================

CREATE INDEX IF NOT EXISTS idx_productos_nombre
ON productos(nombre);

CREATE INDEX IF NOT EXISTS idx_productos_codigo_barras
ON productos(codigo_barras);

CREATE INDEX IF NOT EXISTS idx_productos_categoria
ON productos(categoria_id);

CREATE INDEX IF NOT EXISTS idx_ventas_fecha
ON ventas(fecha);

CREATE INDEX IF NOT EXISTS idx_ventas_usuario
ON ventas(usuario_id);

CREATE INDEX IF NOT EXISTS idx_ventas_metodo_pago
ON ventas(metodo_pago_id);

CREATE INDEX IF NOT EXISTS idx_detalle_ventas_venta
ON detalle_ventas(venta_id);

CREATE INDEX IF NOT EXISTS idx_detalle_ventas_producto
ON detalle_ventas(producto_id);

CREATE INDEX IF NOT EXISTS idx_inventario_producto
ON inventario_movimientos(producto_id);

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

CREATE INDEX IF NOT EXISTS idx_logs_usuario
ON logs(usuario_id);

CREATE INDEX IF NOT EXISTS idx_logs_fecha
ON logs(fecha);

CREATE INDEX IF NOT EXISTS idx_archivos_entidad
ON archivos_multimedia(entidad_tipo, entidad_id);

CREATE INDEX IF NOT EXISTS idx_comprobantes_qr_venta
ON comprobantes_qr(venta_id);

CREATE INDEX IF NOT EXISTS idx_backups_fecha
ON backups(fecha_creacion);

CREATE UNIQUE INDEX IF NOT EXISTS idx_conversion_unidad_unique
ON conversiones_unidades(unidad_origen_id, unidad_destino_id);

CREATE UNIQUE INDEX IF NOT EXISTS idx_permisos_rol_modulo_unique
ON permisos(rol_id, modulo);

CREATE INDEX IF NOT EXISTS idx_usuarios_usuario
ON usuarios(usuario);

CREATE INDEX IF NOT EXISTS idx_usuarios_rol
ON usuarios(rol_id);

CREATE INDEX IF NOT EXISTS idx_usuarios_estado
ON usuarios(estado);