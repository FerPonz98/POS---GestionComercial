import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./Productos.css";

type ProductoVenta = {
  id?: number;
  nombre: string;
  descripcion?: string | null;
  codigo?: string | null;
  codigo_barras?: string | null;
  categoria?: string | null;
  tipo_producto: "simple" | "compuesto";
  inventario_item_id?: number | null;
  inventario_nombre?: string | null;
  inventario_imagen?: string | null;
  cantidad_descuento: number;
  unidad_descuento: string;
  precio_venta: number;
  imagen?: string | null;
  estado?: string | null;
};

type InventarioItem = {
  id?: number;
  nombre: string;
  codigo?: string | null;
  codigo_barras?: string | null;
  categoria?: string | null;
  unidad: string;
  unidad_compra?: string | null;
  contenido_por_unidad?: number | null;
  unidad_contenido?: string | null;
  unidad_principal?: string | null;
  stock_actual: number;
  stock_minimo: number;
  imagen?: string | null;
  estado?: string | null;
};

type CategoriaCatalogo = {
  id: number;
  nombre: string;
  descripcion?: string | null;
  estado: string;
};

type UnidadCatalogo = {
  id: number;
  nombre: string;
  abreviatura: string;
  tipo?: string | null;
  estado: string;
};

type ConversionUnidad = {
  id: number;
  unidad_origen_id: number;
  unidad_destino_id: number;
  factor_conversion: number;
  unidad_origen_nombre?: string | null;
  unidad_origen_abreviatura?: string | null;
  unidad_origen_tipo?: string | null;
  unidad_destino_nombre?: string | null;
  unidad_destino_abreviatura?: string | null;
  unidad_destino_tipo?: string | null;
};

type RecetaProductoVentaItem = {
  id?: number;
  producto_venta_id: number;
  inventario_item_id: number;
  inventario_nombre: string;
  cantidad: number;
  unidad: string;
  estado?: string | null;
};

type PermisosModulo = {
  puede_ver: number;
  puede_crear: number;
  puede_editar: number;
  puede_eliminar: number;
};

type ProductosProps = {
  permisos?: PermisosModulo;
};

type FormProducto = {
  id?: number;
  nombre: string;
  descripcion: string;
  codigo: string;
  codigo_barras: string;
  categoria: string;
  tipo_producto: "simple" | "compuesto";
  inventario_item_id: string;
  cantidad_descuento: string;
  unidad_descuento: string;
  precio_venta: string;
  imagen: string;
};

type FormReceta = {
  id?: number;
  inventario_item_id: string;
  cantidad: string;
  unidad: string;
};

type ItemCarrito = {
  key: string;
  producto: ProductoVenta;
  cantidad: number;
};

type VentaPosRespuesta = {
  venta_id: number;
  mensaje: string;
};

type MetodoPago = "Efectivo" | "QR" | "Tarjeta";

const productoVacio: FormProducto = {
  nombre: "",
  descripcion: "",
  codigo: "",
  codigo_barras: "",
  categoria: "",
  tipo_producto: "simple",
  inventario_item_id: "",
  cantidad_descuento: "1",
  unidad_descuento: "unidad",
  precio_venta: "",
  imagen: "",
};

const recetaVacia: FormReceta = {
  inventario_item_id: "",
  cantidad: "",
  unidad: "unidad",
};

const unidadesFallback: UnidadCatalogo[] = [
  {
    id: -1,
    nombre: "Unidad",
    abreviatura: "unidad",
    tipo: "Cantidad",
    estado: "activo",
  },
  {
    id: -2,
    nombre: "Kilogramo",
    abreviatura: "kg",
    tipo: "Peso",
    estado: "activo",
  },
  {
    id: -3,
    nombre: "Gramo",
    abreviatura: "g",
    tipo: "Peso",
    estado: "activo",
  },
  {
    id: -4,
    nombre: "Miligramo",
    abreviatura: "mg",
    tipo: "Peso",
    estado: "activo",
  },
  {
    id: -5,
    nombre: "Litro",
    abreviatura: "L",
    tipo: "Volumen",
    estado: "activo",
  },
  {
    id: -6,
    nombre: "Mililitro",
    abreviatura: "ml",
    tipo: "Volumen",
    estado: "activo",
  },
];

function money(valor: number): string {
  return Number(valor || 0).toFixed(2);
}

function puede(
  permisos: PermisosModulo | undefined,
  campo: keyof PermisosModulo,
): boolean {
  if (!permisos) return true;
  return Number(permisos[campo] || 0) === 1;
}

function productoKey(producto: ProductoVenta): string {
  return producto.id
    ? `producto-${producto.id}`
    : `producto-${producto.nombre}`;
}

function fechaTicket(): string {
  return new Date().toLocaleString("es-BO", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

async function archivoADataUrl(file: File): Promise<string> {
  return await new Promise((resolve, reject) => {
    const reader = new FileReader();

    reader.onload = () => resolve(String(reader.result || ""));
    reader.onerror = () => reject(new Error("No se pudo leer la imagen."));
    reader.readAsDataURL(file);
  });
}

function normalizarTexto(valor?: string | null): string {
  return String(valor || "")
    .trim()
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "");
}

function normalizarUnidad(valor?: string | null): string {
  const unidad = String(valor || "").trim();

  if (!unidad) return "unidad";

  return unidad;
}

function unirUnidadesSinDuplicar(
  unidadesDb: UnidadCatalogo[],
  unidadesExtra: UnidadCatalogo[],
): UnidadCatalogo[] {
  const mapa = new Map<string, UnidadCatalogo>();

  [...unidadesDb, ...unidadesExtra].forEach((unidad) => {
    const abreviatura = normalizarUnidad(unidad.abreviatura || unidad.nombre);
    const clave = normalizarTexto(abreviatura);

    if (!mapa.has(clave)) {
      mapa.set(clave, {
        ...unidad,
        abreviatura,
      });
    }
  });

  return Array.from(mapa.values());
}

function buscarUnidadCatalogo(
  unidades: UnidadCatalogo[],
  unidadTexto?: string | null,
): UnidadCatalogo | null {
  const texto = normalizarTexto(unidadTexto);

  if (!texto) return null;

  return (
    unidades.find((unidad) => {
      const nombre = normalizarTexto(unidad.nombre);
      const abreviatura = normalizarTexto(unidad.abreviatura);

      return nombre === texto || abreviatura === texto;
    }) || null
  );
}

function obtenerUnidadBaseInventario(item?: InventarioItem | null): string {
  if (!item) return "unidad";

  return normalizarUnidad(
    item.unidad_contenido || item.unidad_principal || item.unidad || "unidad",
  );
}

function unidadesCompatiblesPorTipo(
  unidades: UnidadCatalogo[],
  conversiones: ConversionUnidad[],
  unidadBaseTexto: string,
): UnidadCatalogo[] {
  const unidadBase = buscarUnidadCatalogo(unidades, unidadBaseTexto);

  if (!unidadBase) {
    const soloBase = unidades.filter((unidad) => {
      const abrev = normalizarTexto(unidad.abreviatura);
      const nombre = normalizarTexto(unidad.nombre);
      const base = normalizarTexto(unidadBaseTexto);

      return abrev === base || nombre === base;
    });

    return soloBase.length > 0 ? soloBase : [];
  }

  const tipoBase = normalizarTexto(unidadBase.tipo);
  const idsCompatibles = new Set<number>();

  idsCompatibles.add(unidadBase.id);

  conversiones.forEach((conversion) => {
    const origenEsBase = conversion.unidad_origen_id === unidadBase.id;
    const destinoEsBase = conversion.unidad_destino_id === unidadBase.id;

    if (origenEsBase) {
      idsCompatibles.add(conversion.unidad_destino_id);
    }

    if (destinoEsBase) {
      idsCompatibles.add(conversion.unidad_origen_id);
    }
  });

  const compatibles = unidades.filter((unidad) => {
    const estadoActivo = normalizarTexto(unidad.estado) !== "inactivo";
    const mismoTipo = tipoBase && normalizarTexto(unidad.tipo) === tipoBase;
    const tieneConversion = idsCompatibles.has(unidad.id);

    return estadoActivo && (mismoTipo || tieneConversion);
  });

  if (compatibles.length === 0) {
    return [unidadBase];
  }

  return compatibles;
}

export default function Productos({ permisos }: ProductosProps) {
  const [productos, setProductos] = useState<ProductoVenta[]>([]);
  const [inventario, setInventario] = useState<InventarioItem[]>([]);
  const [categorias, setCategorias] = useState<CategoriaCatalogo[]>([]);
  const [unidades, setUnidades] = useState<UnidadCatalogo[]>(unidadesFallback);
  const [conversiones, setConversiones] = useState<ConversionUnidad[]>([]);

  const [busqueda, setBusqueda] = useState("");
  const [cargando, setCargando] = useState(true);
  const [guardando, setGuardando] = useState(false);
  const [vendiendo, setVendiendo] = useState(false);
  const [mensaje, setMensaje] = useState("");

  const [modalProducto, setModalProducto] = useState(false);
  const [modalReceta, setModalReceta] = useState(false);
  const [modalComprobante, setModalComprobante] = useState(false);
  const [modalDesactivar, setModalDesactivar] = useState<ProductoVenta | null>(
    null,
  );

  const [productoActual, setProductoActual] = useState<ProductoVenta | null>(
    null,
  );
  const [formProducto, setFormProducto] = useState<FormProducto>(productoVacio);
  const [formReceta, setFormReceta] = useState<FormReceta>(recetaVacia);
  const [receta, setReceta] = useState<RecetaProductoVentaItem[]>([]);

  const [carrito, setCarrito] = useState<ItemCarrito[]>([]);
  const [carritoAbierto, setCarritoAbierto] = useState(false);
  const [cliente, setCliente] = useState("");
  const [fechaVenta, setFechaVenta] = useState("");
  const [comprobanteQr, setComprobanteQr] = useState("");
  const [metodoPago, setMetodoPago] = useState<MetodoPago>("Efectivo");
  const [camaraActiva, setCamaraActiva] = useState(false);
  const [streamCamara, setStreamCamara] = useState<MediaStream | null>(null);
  const [ventaIdTicket, setVentaIdTicket] = useState<number | null>(null);

  const videoRef = useRef<HTMLVideoElement | null>(null);

  const vendedorId = 1;
  const vendedorNombre = "Administrador";

  const puedeCrear = puede(permisos, "puede_crear");
  const puedeEditar = puede(permisos, "puede_editar");
  const puedeEliminar = puede(permisos, "puede_eliminar");

  const unidadesDisponibles = useMemo(() => {
    const unidadesDesdeInventario: UnidadCatalogo[] = inventario.flatMap(
      (item, index) => {
        const posibles = [
          item.unidad,
          item.unidad_compra,
          item.unidad_contenido,
          item.unidad_principal,
        ]
          .filter(Boolean)
          .map((valor, subIndex) => ({
            id: -1000 - index * 10 - subIndex,
            nombre: String(valor),
            abreviatura: String(valor),
            tipo: buscarUnidadCatalogo(unidades, String(valor))?.tipo || null,
            estado: "activo",
          }));

        return posibles;
      },
    );

    return unirUnidadesSinDuplicar(
      unidades.filter((unidad) => unidad.estado !== "inactivo"),
      unidadesDesdeInventario,
    );
  }, [unidades, inventario]);

  const productosFiltrados = useMemo(() => {
    const texto = busqueda.trim().toLowerCase();

    if (!texto) return productos;

    return productos.filter((producto) => {
      return [
        producto.nombre,
        producto.categoria,
        producto.codigo,
        producto.codigo_barras,
        producto.inventario_nombre,
      ]
        .filter(Boolean)
        .join(" ")
        .toLowerCase()
        .includes(texto);
    });
  }, [productos, busqueda]);

  const inventarioSimpleSeleccionado = inventario.find(
    (item) => item.id === Number(formProducto.inventario_item_id),
  );

  const inventarioRecetaSeleccionado = inventario.find(
    (item) => item.id === Number(formReceta.inventario_item_id),
  );

  const unidadSimpleActual = obtenerUnidadBaseInventario(
    inventarioSimpleSeleccionado,
  );

  const unidadRecetaActual = obtenerUnidadBaseInventario(
    inventarioRecetaSeleccionado,
  );

  const unidadesCompatiblesSimple = unidadesCompatiblesPorTipo(
    unidadesDisponibles,
    conversiones,
    unidadSimpleActual,
  );

  const unidadesCompatiblesReceta = unidadesCompatiblesPorTipo(
    unidadesDisponibles,
    conversiones,
    unidadRecetaActual,
  );

  const totalCarrito = useMemo(() => {
    return carrito.reduce((suma, item) => {
      return suma + Number(item.producto.precio_venta || 0) * item.cantidad;
    }, 0);
  }, [carrito]);

  const totalItemsCarrito = useMemo(() => {
    return carrito.reduce((suma, item) => suma + item.cantidad, 0);
  }, [carrito]);

  const clienteFinal = cliente.trim() || "Cliente";
  const fechaFinalTicket = fechaVenta || fechaTicket();

  useEffect(() => {
    cargarDatos();
  }, []);

  useEffect(() => {
    if (!mensaje) return;

    const timer = window.setTimeout(() => {
      setMensaje("");
    }, 5000);

    return () => window.clearTimeout(timer);
  }, [mensaje]);

  useEffect(() => {
    if (!camaraActiva || !streamCamara || !videoRef.current) return;

    videoRef.current.srcObject = streamCamara;
    videoRef.current.play().catch(() => {});
  }, [camaraActiva, streamCamara]);

  useEffect(() => {
    return () => {
      if (streamCamara) {
        streamCamara.getTracks().forEach((track) => track.stop());
      }
    };
  }, [streamCamara]);

  useEffect(() => {
    if (!inventarioSimpleSeleccionado) return;

    const existeUnidad = unidadesCompatiblesSimple.some(
      (unidad) =>
        normalizarTexto(unidad.abreviatura) ===
          normalizarTexto(formProducto.unidad_descuento) ||
        normalizarTexto(unidad.nombre) ===
          normalizarTexto(formProducto.unidad_descuento),
    );

    if (!existeUnidad) {
      setFormProducto((prev) => ({
        ...prev,
        unidad_descuento: unidadSimpleActual,
      }));
    }
  }, [
    inventarioSimpleSeleccionado?.id,
    unidadSimpleActual,
    unidadesCompatiblesSimple.length,
  ]);

  useEffect(() => {
    if (!inventarioRecetaSeleccionado) return;

    const existeUnidad = unidadesCompatiblesReceta.some(
      (unidad) =>
        normalizarTexto(unidad.abreviatura) ===
          normalizarTexto(formReceta.unidad) ||
        normalizarTexto(unidad.nombre) === normalizarTexto(formReceta.unidad),
    );

    if (!existeUnidad) {
      setFormReceta((prev) => ({
        ...prev,
        unidad: unidadRecetaActual,
      }));
    }
  }, [
    inventarioRecetaSeleccionado?.id,
    unidadRecetaActual,
    unidadesCompatiblesReceta.length,
  ]);

  async function cargarDatos() {
    try {
      setCargando(true);

      const [
        productosResp,
        inventarioResp,
        categoriasResp,
        unidadesResp,
        conversionesResp,
      ] = await Promise.all([
        invoke<ProductoVenta[]>("listar_productos_venta"),
        invoke<InventarioItem[]>("listar_inventario_items"),
        invoke<CategoriaCatalogo[]>("listar_categorias"),
        invoke<UnidadCatalogo[]>("listar_unidades").catch(
          () => unidadesFallback,
        ),
        invoke<ConversionUnidad[]>("listar_conversiones_unidades").catch(
          () => [],
        ),
      ]);

      setProductos(productosResp || []);
      setInventario(inventarioResp || []);
      setCategorias(categoriasResp || []);
      setUnidades(
        unirUnidadesSinDuplicar(unidadesResp || [], unidadesFallback),
      );
      setConversiones(conversionesResp || []);
    } catch (error) {
      setMensaje(String(error));
    } finally {
      setCargando(false);
    }
  }

  function abrirNuevoProducto() {
    setProductoActual(null);
    setFormProducto({ ...productoVacio });
    setModalProducto(true);
  }

  function abrirEditarProducto(producto: ProductoVenta) {
    setProductoActual(producto);

    setFormProducto({
      id: producto.id,
      nombre: producto.nombre || "",
      descripcion: producto.descripcion || "",
      codigo: producto.codigo || "",
      codigo_barras: producto.codigo_barras || "",
      categoria: producto.categoria || "",
      tipo_producto: producto.tipo_producto || "simple",
      inventario_item_id: producto.inventario_item_id
        ? String(producto.inventario_item_id)
        : "",
      cantidad_descuento: String(producto.cantidad_descuento || 1),
      unidad_descuento: producto.unidad_descuento || "unidad",
      precio_venta: String(producto.precio_venta || ""),
      imagen: producto.imagen || "",
    });

    setModalProducto(true);
  }

  async function guardarProducto() {
    try {
      setGuardando(true);

      const precio = Number(formProducto.precio_venta || 0);
      const cantidadDescuento = Number(formProducto.cantidad_descuento || 0);

      const itemSeleccionado =
        formProducto.tipo_producto === "simple"
          ? inventario.find(
              (item) => item.id === Number(formProducto.inventario_item_id),
            )
          : null;

      const nombreFinal =
        formProducto.tipo_producto === "simple"
          ? formProducto.nombre.trim() || itemSeleccionado?.nombre || ""
          : formProducto.nombre.trim();

      if (!nombreFinal) {
        setMensaje(
          formProducto.tipo_producto === "simple"
            ? "Selecciona un producto de inventario o escribe un nombre."
            : "El nombre del producto compuesto es obligatorio.",
        );
        return;
      }

      if (precio < 0) {
        setMensaje("El precio de venta no puede ser negativo.");
        return;
      }

      if (formProducto.tipo_producto === "simple") {
        if (!formProducto.inventario_item_id) {
          setMensaje(
            "Para producto simple debes seleccionar un producto de inventario.",
          );
          return;
        }

        if (cantidadDescuento <= 0) {
          setMensaje("La cantidad a descontar debe ser mayor a cero.");
          return;
        }

        if (!formProducto.unidad_descuento.trim()) {
          setMensaje("Selecciona la unidad que se descontará del inventario.");
          return;
        }
      }

      await invoke("guardar_producto_venta", {
        producto: {
          id: formProducto.id,
          nombre: nombreFinal,
          descripcion: formProducto.descripcion.trim() || null,
          codigo: formProducto.codigo.trim() || null,
          codigo_barras: formProducto.codigo_barras.trim() || null,
          categoria: formProducto.categoria.trim() || null,
          tipo_producto: formProducto.tipo_producto,
          inventario_item_id:
            formProducto.tipo_producto === "simple" &&
            formProducto.inventario_item_id
              ? Number(formProducto.inventario_item_id)
              : null,
          cantidad_descuento:
            formProducto.tipo_producto === "simple" ? cantidadDescuento : 0,
          unidad_descuento:
            formProducto.tipo_producto === "simple"
              ? normalizarUnidad(formProducto.unidad_descuento)
              : "",
          precio_venta: precio,
          imagen:
            formProducto.tipo_producto === "compuesto"
              ? formProducto.imagen || null
              : null,
          estado: "activo",
        },
      });

      setModalProducto(false);
      setMensaje(
        productoActual
          ? "Producto actualizado correctamente."
          : "Producto creado correctamente.",
      );
      await cargarDatos();
    } catch (error) {
      setMensaje(String(error));
    } finally {
      setGuardando(false);
    }
  }

  async function desactivarProducto() {
    if (!modalDesactivar?.id) return;

    try {
      setGuardando(true);

      await invoke("desactivar_producto_venta", {
        id: modalDesactivar.id,
      });

      setModalDesactivar(null);
      setMensaje("Producto desactivado correctamente.");
      await cargarDatos();
    } catch (error) {
      setModalDesactivar(null);
      setMensaje(String(error));
    } finally {
      setGuardando(false);
    }
  }

  async function abrirReceta(producto: ProductoVenta) {
    if (!producto.id) return;

    if (producto.tipo_producto !== "compuesto") {
      setMensaje("La receta solo se configura para productos compuestos.");
      return;
    }

    try {
      setProductoActual(producto);
      setFormReceta({ ...recetaVacia });
      setModalReceta(true);

      const resp = await invoke<RecetaProductoVentaItem[]>(
        "listar_receta_producto_venta",
        {
          productoVentaId: producto.id,
        },
      );

      setReceta(resp || []);
    } catch (error) {
      setMensaje(String(error));
    }
  }

  async function cargarReceta(productoId: number) {
    const resp = await invoke<RecetaProductoVentaItem[]>(
      "listar_receta_producto_venta",
      {
        productoVentaId: productoId,
      },
    );

    setReceta(resp || []);
  }

  async function guardarReceta() {
    if (!productoActual?.id) return;

    try {
      setGuardando(true);

      const cantidad = Number(formReceta.cantidad || 0);

      if (!formReceta.inventario_item_id) {
        setMensaje("Selecciona un producto de inventario.");
        return;
      }

      if (cantidad <= 0) {
        setMensaje("La cantidad debe ser mayor a cero.");
        return;
      }

      if (!formReceta.unidad.trim()) {
        setMensaje("Selecciona la unidad de descuento.");
        return;
      }

      await invoke("guardar_receta_producto_venta", {
        item: {
          id: formReceta.id,
          producto_venta_id: productoActual.id,
          inventario_item_id: Number(formReceta.inventario_item_id),
          cantidad,
          unidad: normalizarUnidad(formReceta.unidad),
        },
      });

      setFormReceta({ ...recetaVacia });
      setMensaje("Insumo agregado correctamente.");
      await cargarReceta(productoActual.id);
    } catch (error) {
      setMensaje(String(error));
    } finally {
      setGuardando(false);
    }
  }

  async function eliminarInsumoReceta(id?: number) {
    if (!id || !productoActual?.id) return;

    try {
      setGuardando(true);

      await invoke("eliminar_receta_producto_venta", { id });

      setMensaje("Insumo eliminado correctamente.");
      await cargarReceta(productoActual.id);
    } catch (error) {
      setMensaje(String(error));
    } finally {
      setGuardando(false);
    }
  }

  async function seleccionarImagen(event: React.ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];

    if (!file) return;

    try {
      const dataUrl = await archivoADataUrl(file);

      setFormProducto((prev) => ({
        ...prev,
        imagen: dataUrl,
      }));
    } catch (error) {
      setMensaje(String(error));
    }
  }

  function cambiarTipoProducto(tipo: "simple" | "compuesto") {
    setFormProducto((prev) => ({
      ...prev,
      tipo_producto: tipo,
      inventario_item_id: "",
      cantidad_descuento: tipo === "simple" ? "1" : "0",
      unidad_descuento: tipo === "simple" ? "unidad" : "",
      imagen: tipo === "compuesto" ? prev.imagen : "",
    }));
  }

  function seleccionarInventarioSimple(id: string) {
    const itemSeleccionado = inventario.find((item) => item.id === Number(id));
    const unidadBase = obtenerUnidadBaseInventario(itemSeleccionado);

    setFormProducto((prev) => ({
      ...prev,
      inventario_item_id: id,
      nombre: prev.nombre.trim() ? prev.nombre : itemSeleccionado?.nombre || "",
      unidad_descuento: normalizarUnidad(unidadBase),
    }));
  }

  function seleccionarInventarioReceta(id: string) {
    const itemSeleccionado = inventario.find((item) => item.id === Number(id));
    const unidadBase = obtenerUnidadBaseInventario(itemSeleccionado);

    setFormReceta((prev) => ({
      ...prev,
      inventario_item_id: id,
      unidad: normalizarUnidad(unidadBase),
    }));
  }

  function venderProducto(producto: ProductoVenta) {
    const key = productoKey(producto);

    setCarrito((actual) => {
      const existe = actual.find((item) => item.key === key);

      if (existe) {
        return actual.map((item) =>
          item.key === key
            ? {
                ...item,
                cantidad: item.cantidad + 1,
              }
            : item,
        );
      }

      return [
        ...actual,
        {
          key,
          producto,
          cantidad: 1,
        },
      ];
    });

    setCarritoAbierto(true);
    setMensaje(`${producto.nombre} agregado al carrito.`);
  }

  function aumentarCantidadCarrito(key: string) {
    setCarrito((actual) =>
      actual.map((item) =>
        item.key === key
          ? {
              ...item,
              cantidad: item.cantidad + 1,
            }
          : item,
      ),
    );
  }

  function reducirCantidadCarrito(key: string) {
    setCarrito((actual) =>
      actual
        .map((item) =>
          item.key === key
            ? {
                ...item,
                cantidad: item.cantidad - 1,
              }
            : item,
        )
        .filter((item) => item.cantidad > 0),
    );
  }

  function quitarProductoCarrito(key: string) {
    setCarrito((actual) => actual.filter((item) => item.key !== key));
  }

  function limpiarCarrito() {
    setCarrito([]);
    setComprobanteQr("");
    setMetodoPago("Efectivo");
    cerrarCamaraComprobante();
  }

  function abrirModalComprobante() {
    if (carrito.length === 0) {
      setMensaje("Agrega productos al carrito antes de vender.");
      return;
    }

    const productoSinId = carrito.find((item) => !item.producto.id);

    if (productoSinId) {
      setMensaje(
        `El producto "${productoSinId.producto.nombre}" no tiene ID válido. Actualiza la lista de productos e intenta de nuevo.`,
      );
      return;
    }

    setModalComprobante(true);
  }

  function cerrarModalComprobante() {
    cerrarCamaraComprobante();
    setModalComprobante(false);
  }

  function cambiarMetodoPago(nuevoMetodo: MetodoPago) {
    setMetodoPago(nuevoMetodo);

    if (nuevoMetodo !== "QR") {
      setComprobanteQr("");
      cerrarCamaraComprobante();
    }
  }

  async function abrirCamaraComprobante() {
    try {
      if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
        setMensaje("Tu equipo no permite acceder a la cámara.");
        return;
      }

      if (streamCamara) {
        streamCamara.getTracks().forEach((track) => track.stop());
      }

      const stream = await navigator.mediaDevices.getUserMedia({
        video: true,
        audio: false,
      });

      setStreamCamara(stream);
      setCamaraActiva(true);
    } catch (error) {
      setMensaje(
        "No se pudo abrir la cámara. Revisa los permisos de cámara en Windows.",
      );
    }
  }

  function cerrarCamaraComprobante() {
    if (streamCamara) {
      streamCamara.getTracks().forEach((track) => track.stop());
    }

    setStreamCamara(null);
    setCamaraActiva(false);

    if (videoRef.current) {
      videoRef.current.srcObject = null;
    }
  }

  function tomarFotoComprobante() {
    if (!videoRef.current) {
      setMensaje("La cámara todavía no está lista.");
      return;
    }

    const video = videoRef.current;
    const canvas = document.createElement("canvas");

    canvas.width = video.videoWidth || 1280;
    canvas.height = video.videoHeight || 720;

    const context = canvas.getContext("2d");

    if (!context) {
      setMensaje("No se pudo capturar la imagen.");
      return;
    }

    context.drawImage(video, 0, 0, canvas.width, canvas.height);

    const imagen = canvas.toDataURL("image/jpeg", 0.85);

    setComprobanteQr(imagen);
    cerrarCamaraComprobante();
    setMensaje("Comprobante capturado correctamente.");
  }

  function quitarComprobanteQr() {
    setComprobanteQr("");
  }

  async function confirmarVentaEImprimir() {
    if (carrito.length === 0) {
      setMensaje("Agrega productos al carrito antes de vender.");
      return;
    }

    const productoSinId = carrito.find((item) => !item.producto.id);

    if (productoSinId) {
      setMensaje(
        `El producto "${productoSinId.producto.nombre}" no tiene ID válido. Actualiza la lista de productos e intenta de nuevo.`,
      );
      return;
    }

    try {
      setVendiendo(true);
      setMensaje("");

      const fechaActual = fechaTicket();
      const clienteFinalVenta = cliente.trim() || "Cliente";
      const comprobanteFinal = metodoPago === "QR" ? comprobanteQr || "" : "";

      setFechaVenta(fechaActual);
      setVentaIdTicket(null);

      const respuesta = await invoke<VentaPosRespuesta>("crear_venta", {
        venta: {
          usuario_id: vendedorId,
          cliente_id: null,
          cliente_nombre: clienteFinalVenta,
          metodo_pago: metodoPago,
          descuento_total: 0,
          comprobante_qr: comprobanteFinal || null,
          observacion: `Vendedor: ${vendedorNombre}`,
          items: carrito.map((item) => ({
            producto_id: item.producto.id,
            nombre: item.producto.nombre,
            cantidad: Number(item.cantidad || 0),
            precio_unitario: Number(item.producto.precio_venta || 0),
            descuento: 0,
          })),
        },
      });

      setVentaIdTicket(respuesta?.venta_id || null);
      setMensaje(
        respuesta?.mensaje ||
          `Venta registrada correctamente. Código de venta: ${respuesta?.venta_id}`,
      );

      await cargarDatos();

      window.setTimeout(() => {
        window.print();

        window.setTimeout(() => {
          setCarrito([]);
          setCliente("");
          setComprobanteQr("");
          setMetodoPago("Efectivo");
          setVentaIdTicket(null);
          cerrarCamaraComprobante();
          setModalComprobante(false);
          setCarritoAbierto(false);
          setFechaVenta("");
        }, 700);
      }, 250);
    } catch (error) {
      console.error("Error registrando venta:", error);
      setMensaje(`No se pudo registrar la venta: ${String(error)}`);
    } finally {
      setVendiendo(false);
    }
  }

  return (
    <section className="productos-page">
      <button
        type="button"
        className="productos-carrito-flotante"
        onClick={() => setCarritoAbierto(true)}
        aria-label="Abrir carrito"
        title="Abrir carrito"
      >
        <span className="productos-carrito-icono">🛒</span>

        {totalItemsCarrito > 0 && (
          <strong className="productos-carrito-contador">
            {totalItemsCarrito}
          </strong>
        )}
      </button>

      <header className="productos-hero">
        <div>
          <span className="productos-kicker">Catálogo de venta</span>
          <h1>Productos</h1>
          <p>
            Administra los productos que aparecerán en el POS. Puedes crear
            productos simples desde inventario o productos compuestos con
            receta.
          </p>
        </div>

        <div className="productos-hero-actions">
          <button
            className="productos-btn productos-btn-light"
            onClick={cargarDatos}
          >
            Actualizar
          </button>

          {puedeCrear && (
            <button
              className="productos-btn productos-btn-primary"
              onClick={abrirNuevoProducto}
            >
              Nuevo producto
            </button>
          )}
        </div>
      </header>

      {mensaje && <div className="productos-alerta">{mensaje}</div>}

      <section className="productos-toolbar">
        <div className="productos-search">
          <span>Buscar</span>
          <input
            value={busqueda}
            onChange={(event) => setBusqueda(event.target.value)}
            placeholder="Nombre, categoría, código o inventario..."
          />
        </div>

        <div className="productos-resumen">
          <strong>{productos.length}</strong>
          <span>productos activos</span>
        </div>
      </section>

      {cargando ? (
        <div className="productos-loading">Cargando productos...</div>
      ) : productosFiltrados.length === 0 ? (
        <div className="productos-empty">
          <div>
            <h3>No hay productos para mostrar</h3>
            <p>Crea productos para que luego puedan venderse desde el POS.</p>
          </div>
        </div>
      ) : (
        <div className="productos-grid">
          {productosFiltrados.map((producto) => (
            <article className="producto-card" key={producto.id}>
              <div className="producto-img">
                {producto.tipo_producto === "simple" &&
                producto.inventario_imagen ? (
                  <img src={producto.inventario_imagen} alt={producto.nombre} />
                ) : producto.imagen ? (
                  <img src={producto.imagen} alt={producto.nombre} />
                ) : (
                  <span>{producto.nombre.slice(0, 2).toUpperCase()}</span>
                )}
              </div>

              <div className="producto-info">
                <div className="producto-top">
                  <h3>{producto.nombre}</h3>
                  <span className="producto-estado">Activo</span>
                </div>

                <div className="producto-meta producto-meta-simple">
                  <div>
                    <span>Categoría</span>
                    <strong>{producto.categoria || "Sin categoría"}</strong>
                  </div>

                  <div>
                    <span>Precio de venta</span>
                    <strong>Bs {money(producto.precio_venta)}</strong>
                  </div>
                </div>
              </div>

              <div className="producto-actions">
                <button
                  className="productos-btn productos-btn-sale"
                  onClick={() => venderProducto(producto)}
                >
                  Vender
                </button>

                {puedeEditar && (
                  <button
                    className="productos-btn productos-btn-light"
                    onClick={() => abrirEditarProducto(producto)}
                  >
                    Editar
                  </button>
                )}

                {puedeEditar && producto.tipo_producto === "compuesto" && (
                  <button
                    className="productos-btn productos-btn-light"
                    onClick={() => abrirReceta(producto)}
                  >
                    Receta
                  </button>
                )}

                {puedeEliminar && (
                  <button
                    className="productos-btn productos-btn-danger"
                    onClick={() => setModalDesactivar(producto)}
                  >
                    Desactivar
                  </button>
                )}
              </div>
            </article>
          ))}
        </div>
      )}

      {carritoAbierto && (
        <div className="productos-carrito-overlay">
          <aside className="productos-carrito-panel">
            <div className="productos-carrito-header">
              <div>
                <h2>Carrito de venta</h2>
              </div>

              <button
                type="button"
                className="productos-carrito-cerrar"
                onClick={() => setCarritoAbierto(false)}
              >
                ×
              </button>
            </div>

            <label className="productos-cliente-field">
              Nombre del cliente
              <input
                value={cliente}
                onChange={(event) => setCliente(event.target.value)}
                placeholder="Cliente"
              />
              <small>Si lo dejas vacío, se usará Cliente.</small>
            </label>

            <div className="productos-carrito-lista">
              {carrito.length === 0 ? (
                <div className="productos-carrito-vacio">
                  No hay productos agregados.
                </div>
              ) : (
                carrito.map((item) => (
                  <article className="productos-carrito-item" key={item.key}>
                    <div>
                      <h3>{item.producto.nombre}</h3>
                      <p>Bs {money(item.producto.precio_venta)}</p>
                    </div>

                    <div className="productos-carrito-controles">
                      <button
                        type="button"
                        onClick={() => reducirCantidadCarrito(item.key)}
                      >
                        -
                      </button>

                      <strong>{item.cantidad}</strong>

                      <button
                        type="button"
                        onClick={() => aumentarCantidadCarrito(item.key)}
                      >
                        +
                      </button>
                    </div>

                    <div className="productos-carrito-subtotal">
                      <strong>
                        Bs{" "}
                        {money(
                          Number(item.producto.precio_venta || 0) *
                            item.cantidad,
                        )}
                      </strong>

                      <button
                        type="button"
                        onClick={() => quitarProductoCarrito(item.key)}
                      >
                        Quitar
                      </button>
                    </div>
                  </article>
                ))
              )}
            </div>

            <div className="productos-carrito-footer">
              <div className="productos-carrito-total">
                <span>Total</span>
                <strong>Bs {money(totalCarrito)}</strong>
              </div>

              <div className="productos-carrito-acciones productos-carrito-acciones-una">
                <button
                  type="button"
                  className="productos-btn productos-btn-light"
                  onClick={limpiarCarrito}
                  disabled={carrito.length === 0 || vendiendo}
                >
                  Vaciar
                </button>

                <button
                  type="button"
                  className="productos-btn productos-btn-sale"
                  onClick={abrirModalComprobante}
                  disabled={carrito.length === 0 || vendiendo}
                >
                  {vendiendo ? "Vendiendo..." : "Vender e imprimir"}
                </button>
              </div>
            </div>
          </aside>
        </div>
      )}

      <div id="ticket-thermal-print">
        <div className="ticket-copy">
          <div className="ticket-center">
            <strong className="ticket-business">GESTIÓN COMERCIAL</strong>
            <span>COPIA CLIENTE</span>
            <span>{fechaFinalTicket}</span>
          </div>

          <div className="ticket-line" />

          <div className="ticket-row">
            <span>Nro. venta:</span>
            <strong>{ventaIdTicket ? `#${ventaIdTicket}` : "-"}</strong>
          </div>

          <div className="ticket-row">
            <span>Vendedor:</span>
            <strong>{vendedorNombre}</strong>
          </div>

          <div className="ticket-row">
            <span>Cliente:</span>
            <strong>{clienteFinal}</strong>
          </div>

          <div className="ticket-row">
            <span>Pago:</span>
            <strong>{metodoPago}</strong>
          </div>

          <div className="ticket-line" />

          {carrito.map((item) => (
            <div className="ticket-item" key={`cliente-${item.key}`}>
              <div>
                <strong>{item.producto.nombre}</strong>
                <span>
                  {item.cantidad} x Bs {money(item.producto.precio_venta)}
                </span>
              </div>

              <strong>
                Bs{" "}
                {money(Number(item.producto.precio_venta || 0) * item.cantidad)}
              </strong>
            </div>
          ))}

          <div className="ticket-line" />

          <div className="ticket-total">
            <span>TOTAL</span>
            <strong>Bs {money(totalCarrito)}</strong>
          </div>

          <div className="ticket-line" />

          <div className="ticket-center">
            <span>Gracias por su compra</span>
          </div>
        </div>

        <div className="ticket-copy">
          <div className="ticket-center">
            <strong className="ticket-business">GESTIÓN COMERCIAL</strong>
            <span>COPIA NEGOCIO</span>
            <span>{fechaFinalTicket}</span>
          </div>

          <div className="ticket-line" />

          <div className="ticket-row">
            <span>Nro. venta:</span>
            <strong>{ventaIdTicket ? `#${ventaIdTicket}` : "-"}</strong>
          </div>

          <div className="ticket-row">
            <span>Vendedor:</span>
            <strong>{vendedorNombre}</strong>
          </div>

          <div className="ticket-row">
            <span>Cliente:</span>
            <strong>{clienteFinal}</strong>
          </div>

          <div className="ticket-row">
            <span>Pago:</span>
            <strong>{metodoPago}</strong>
          </div>

          <div className="ticket-line" />

          {carrito.map((item) => (
            <div className="ticket-item" key={`negocio-${item.key}`}>
              <div>
                <strong>{item.producto.nombre}</strong>
                <span>
                  {item.cantidad} x Bs {money(item.producto.precio_venta)}
                </span>
              </div>

              <strong>
                Bs{" "}
                {money(Number(item.producto.precio_venta || 0) * item.cantidad)}
              </strong>
            </div>
          ))}

          <div className="ticket-line" />

          <div className="ticket-total">
            <span>TOTAL</span>
            <strong>Bs {money(totalCarrito)}</strong>
          </div>

          <div className="ticket-line" />

          <div className="ticket-center">
            <span>Registro interno del negocio</span>
          </div>
        </div>
      </div>

      {modalComprobante && (
        <div className="productos-modal-backdrop">
          <div className="productos-modal productos-modal-sm productos-cierre-venta-modal">
            <div className="productos-modal-header">
              <div>
                <h2>Cerrar venta</h2>
                <p>
                  Selecciona el método de pago. Si eliges QR puedes tomar foto
                  del comprobante con la cámara.
                </p>
              </div>

              <button
                className="productos-modal-close"
                onClick={cerrarModalComprobante}
                disabled={vendiendo}
              >
                ×
              </button>
            </div>

            <div className="productos-cierre-resumen">
              <div>
                <span>Cliente</span>
                <strong>{clienteFinal}</strong>
              </div>

              <div>
                <span>Vendedor</span>
                <strong>{vendedorNombre}</strong>
              </div>

              <div>
                <span>Total</span>
                <strong>Bs {money(totalCarrito)}</strong>
              </div>

              <div>
                <span>Pago</span>
                <strong>{metodoPago}</strong>
              </div>
            </div>

            <div className="productos-metodo-pago-box">
              <strong>Método de pago</strong>

              <div className="productos-metodo-pago-grid">
                <button
                  type="button"
                  className={metodoPago === "Efectivo" ? "activo" : ""}
                  onClick={() => cambiarMetodoPago("Efectivo")}
                  disabled={vendiendo}
                >
                  Efectivo
                </button>

                <button
                  type="button"
                  className={metodoPago === "QR" ? "activo" : ""}
                  onClick={() => cambiarMetodoPago("QR")}
                  disabled={vendiendo}
                >
                  QR
                </button>

                <button
                  type="button"
                  className={metodoPago === "Tarjeta" ? "activo" : ""}
                  onClick={() => cambiarMetodoPago("Tarjeta")}
                  disabled={vendiendo}
                >
                  Tarjeta
                </button>
              </div>
            </div>

            {metodoPago === "QR" && (
              <div className="productos-comprobante-box">
                <div>
                  <strong>Comprobante QR con cámara</strong>
                  <p>
                    Opcional. Presiona abrir cámara, enfoca el comprobante y
                    toma la foto. No se permite seleccionar archivo.
                  </p>
                </div>

                {!camaraActiva && !comprobanteQr && (
                  <button
                    type="button"
                    className="productos-comprobante-camara"
                    onClick={abrirCamaraComprobante}
                    disabled={vendiendo}
                  >
                    Abrir cámara
                  </button>
                )}

                {camaraActiva && (
                  <div className="productos-camara-box">
                    <video ref={videoRef} autoPlay playsInline muted />

                    <div className="productos-camara-actions">
                      <button
                        type="button"
                        className="productos-btn productos-btn-sale"
                        onClick={tomarFotoComprobante}
                        disabled={vendiendo}
                      >
                        Tomar foto
                      </button>

                      <button
                        type="button"
                        className="productos-btn productos-btn-light"
                        onClick={cerrarCamaraComprobante}
                        disabled={vendiendo}
                      >
                        Cancelar cámara
                      </button>
                    </div>
                  </div>
                )}

                {comprobanteQr && (
                  <div className="productos-comprobante-preview">
                    <img src={comprobanteQr} alt="Comprobante QR" />

                    <div className="productos-camara-actions">
                      <button
                        type="button"
                        className="productos-btn productos-btn-light"
                        onClick={() => {
                          quitarComprobanteQr();
                          abrirCamaraComprobante();
                        }}
                        disabled={vendiendo}
                      >
                        Tomar otra foto
                      </button>

                      <button
                        type="button"
                        className="productos-btn productos-btn-danger"
                        onClick={quitarComprobanteQr}
                        disabled={vendiendo}
                      >
                        Quitar comprobante
                      </button>
                    </div>
                  </div>
                )}
              </div>
            )}

            <div className="productos-modal-actions productos-cierre-actions productos-cierre-actions-una">
              <button
                className="productos-btn productos-btn-sale"
                onClick={confirmarVentaEImprimir}
                disabled={vendiendo}
              >
                {vendiendo ? "Vendiendo..." : "Vender e imprimir"}
              </button>
            </div>
          </div>
        </div>
      )}

      {modalProducto && (
        <div className="productos-modal-backdrop">
          <div className="productos-modal productos-modal-lg">
            <div className="productos-modal-header">
              <div>
                <h2>{productoActual ? "Editar producto" : "Nuevo producto"}</h2>
                <p>
                  Producto simple usa inventario. Producto compuesto usa imagen
                  propia y receta.
                </p>
              </div>

              <button
                className="productos-modal-close"
                onClick={() => setModalProducto(false)}
              >
                ×
              </button>
            </div>

            <div className="productos-form-grid">
              <div className="productos-tipo-selector productos-form-full">
                <button
                  type="button"
                  className={
                    formProducto.tipo_producto === "simple" ? "activo" : ""
                  }
                  onClick={() => cambiarTipoProducto("simple")}
                >
                  <strong>Producto simple</strong>
                  <span>Usa un solo producto de inventario.</span>
                </button>

                <button
                  type="button"
                  className={
                    formProducto.tipo_producto === "compuesto" ? "activo" : ""
                  }
                  onClick={() => cambiarTipoProducto("compuesto")}
                >
                  <strong>Producto compuesto</strong>
                  <span>Usa varios productos de inventario en receta.</span>
                </button>
              </div>

              <label>
                {formProducto.tipo_producto === "simple"
                  ? "Nombre para venta (opcional)"
                  : "Nombre del producto"}
                <input
                  value={formProducto.nombre}
                  onChange={(event) =>
                    setFormProducto((prev) => ({
                      ...prev,
                      nombre: event.target.value,
                    }))
                  }
                  placeholder={
                    formProducto.tipo_producto === "simple"
                      ? "Si lo dejas vacío, usará el nombre del inventario"
                      : "Ej: Milkshake"
                  }
                />

                {formProducto.tipo_producto === "simple" && (
                  <small className="productos-field-help">
                    Si no escribes un nombre, se usará el del producto de
                    inventario seleccionado.
                  </small>
                )}
              </label>

              <label>
                Precio de venta
                <input
                  type="number"
                  min="0"
                  step="0.01"
                  value={formProducto.precio_venta}
                  onChange={(event) =>
                    setFormProducto((prev) => ({
                      ...prev,
                      precio_venta: event.target.value,
                    }))
                  }
                  placeholder="0.00"
                />
              </label>

              <label>
                Categoría
                <input
                  list="lista-categorias-productos"
                  value={formProducto.categoria}
                  onChange={(event) =>
                    setFormProducto((prev) => ({
                      ...prev,
                      categoria: event.target.value,
                    }))
                  }
                  placeholder="Ej: Bebidas"
                />
                <datalist id="lista-categorias-productos">
                  {categorias.map((categoria) => (
                    <option value={categoria.nombre} key={categoria.id} />
                  ))}
                </datalist>
              </label>

              <label>
                Código interno
                <input
                  value={formProducto.codigo}
                  onChange={(event) =>
                    setFormProducto((prev) => ({
                      ...prev,
                      codigo: event.target.value,
                    }))
                  }
                  placeholder="Ej: PROD-001"
                />
              </label>

              <label>
                Código de barras
                <input
                  value={formProducto.codigo_barras}
                  onChange={(event) =>
                    setFormProducto((prev) => ({
                      ...prev,
                      codigo_barras: event.target.value,
                    }))
                  }
                  placeholder="Opcional"
                />
              </label>

              {formProducto.tipo_producto === "simple" && (
                <>
                  <label>
                    Producto de inventario
                    <select
                      value={formProducto.inventario_item_id}
                      onChange={(event) =>
                        seleccionarInventarioSimple(event.target.value)
                      }
                    >
                      <option value="">
                        Seleccionar producto de inventario
                      </option>

                      {inventario.map((item) => (
                        <option value={item.id} key={item.id}>
                          {item.nombre} - stock {item.stock_actual}{" "}
                          {item.unidad}
                        </option>
                      ))}
                    </select>
                  </label>

                  <div className="productos-inventario-preview">
                    {inventarioSimpleSeleccionado ? (
                      <>
                        <div className="productos-inventario-img">
                          {inventarioSimpleSeleccionado.imagen ? (
                            <img
                              src={inventarioSimpleSeleccionado.imagen}
                              alt={inventarioSimpleSeleccionado.nombre}
                            />
                          ) : (
                            <span>
                              {inventarioSimpleSeleccionado.nombre
                                .slice(0, 2)
                                .toUpperCase()}
                            </span>
                          )}
                        </div>

                        <div>
                          <strong>{inventarioSimpleSeleccionado.nombre}</strong>
                          <p>
                            Stock actual:{" "}
                            {inventarioSimpleSeleccionado.stock_actual}{" "}
                            {inventarioSimpleSeleccionado.unidad}
                          </p>
                          <p>Unidad base: {unidadSimpleActual}</p>
                        </div>
                      </>
                    ) : (
                      <>
                        <div className="productos-inventario-img">
                          <span>IMG</span>
                        </div>

                        <div>
                          <strong>Selecciona un producto</strong>
                          <p>
                            La imagen y los datos se tomarán del producto de
                            inventario elegido.
                          </p>
                        </div>
                      </>
                    )}
                  </div>

                  <label>
                    Cantidad a descontar por venta
                    <div className="productos-cantidad-inline">
                      <input
                        type="number"
                        min="0"
                        step="0.01"
                        value={formProducto.cantidad_descuento}
                        onChange={(event) =>
                          setFormProducto((prev) => ({
                            ...prev,
                            cantidad_descuento: event.target.value,
                          }))
                        }
                        placeholder="Ej: 250"
                      />

                      <select
                        className="productos-unidad-select"
                        value={formProducto.unidad_descuento}
                        onChange={(event) =>
                          setFormProducto((prev) => ({
                            ...prev,
                            unidad_descuento: event.target.value,
                          }))
                        }
                        disabled={!inventarioSimpleSeleccionado}
                      >
                        {unidadesCompatiblesSimple.length === 0 ? (
                          <option value={unidadSimpleActual}>
                            {unidadSimpleActual}
                          </option>
                        ) : (
                          unidadesCompatiblesSimple.map((unidad) => (
                            <option
                              value={unidad.abreviatura}
                              key={`${unidad.id}-${unidad.abreviatura}`}
                            >
                              {unidad.nombre} ({unidad.abreviatura})
                            </option>
                          ))
                        )}
                      </select>
                    </div>
                    <small className="productos-field-help">
                      Solo se muestran unidades compatibles con el inventario
                      seleccionado.
                    </small>
                  </label>
                </>
              )}

              {formProducto.tipo_producto === "compuesto" && (
                <>
                  <div className="productos-compuesto-info productos-form-full">
                    <strong>Producto compuesto</strong>
                    <p>
                      Primero guarda el producto. Luego entra al botón Receta
                      para escoger los insumos y definir cuánto se descontará de
                      cada uno.
                    </p>
                  </div>

                  <div className="productos-image-box">
                    <div className="productos-image-preview">
                      {formProducto.imagen ? (
                        <img src={formProducto.imagen} alt="Vista previa" />
                      ) : (
                        <span>IMG</span>
                      )}
                    </div>

                    <div>
                      <strong>Imagen del producto para venta</strong>
                      <p>
                        Esta imagen será la que se muestre en el catálogo de
                        productos y en el POS.
                      </p>
                      <input
                        type="file"
                        accept="image/*"
                        onChange={seleccionarImagen}
                      />
                    </div>
                  </div>
                </>
              )}

              <label className="productos-form-full">
                Descripción
                <textarea
                  value={formProducto.descripcion}
                  onChange={(event) =>
                    setFormProducto((prev) => ({
                      ...prev,
                      descripcion: event.target.value,
                    }))
                  }
                  placeholder="Descripción corta del producto..."
                />
              </label>
            </div>

            <div className="productos-modal-actions">
              <button
                className="productos-btn productos-btn-light"
                onClick={() => setModalProducto(false)}
              >
                Cancelar
              </button>

              <button
                className="productos-btn productos-btn-primary"
                onClick={guardarProducto}
                disabled={guardando}
              >
                {guardando ? "Guardando..." : "Guardar producto"}
              </button>
            </div>
          </div>
        </div>
      )}

      {modalReceta && productoActual && (
        <div className="productos-modal-backdrop">
          <div className="productos-modal productos-modal-lg">
            <div className="productos-modal-header">
              <div>
                <h2>Receta de {productoActual.nombre}</h2>
                <p>
                  Agrega los insumos que se descontarán del inventario al vender
                  este producto.
                </p>
              </div>

              <button
                className="productos-modal-close"
                onClick={() => setModalReceta(false)}
              >
                ×
              </button>
            </div>

            <div className="productos-receta-form">
              <select
                value={formReceta.inventario_item_id}
                onChange={(event) =>
                  seleccionarInventarioReceta(event.target.value)
                }
              >
                <option value="">Seleccionar inventario</option>

                {inventario.map((item) => (
                  <option value={item.id} key={item.id}>
                    {item.nombre} - stock {item.stock_actual} {item.unidad}
                  </option>
                ))}
              </select>

              <input
                type="number"
                min="0"
                step="0.01"
                value={formReceta.cantidad}
                onChange={(event) =>
                  setFormReceta((prev) => ({
                    ...prev,
                    cantidad: event.target.value,
                  }))
                }
                placeholder="Cantidad"
              />

              <select
                value={formReceta.unidad}
                onChange={(event) =>
                  setFormReceta((prev) => ({
                    ...prev,
                    unidad: event.target.value,
                  }))
                }
                disabled={!inventarioRecetaSeleccionado}
              >
                {unidadesCompatiblesReceta.length === 0 ? (
                  <option value={unidadRecetaActual}>
                    {unidadRecetaActual}
                  </option>
                ) : (
                  unidadesCompatiblesReceta.map((unidad) => (
                    <option
                      value={unidad.abreviatura}
                      key={`${unidad.id}-${unidad.abreviatura}-receta`}
                    >
                      {unidad.nombre} ({unidad.abreviatura})
                    </option>
                  ))
                )}
              </select>

              <button
                className="productos-btn productos-btn-primary"
                onClick={guardarReceta}
                disabled={guardando}
              >
                Agregar
              </button>
            </div>

            <div className="productos-receta-list">
              {receta.length === 0 ? (
                <div className="productos-empty-small">
                  Este producto todavía no tiene insumos configurados.
                </div>
              ) : (
                receta.map((item) => (
                  <div className="productos-receta-row" key={item.id}>
                    <div>
                      <strong>{item.inventario_nombre}</strong>
                      <span>
                        {item.cantidad} {item.unidad}
                      </span>
                    </div>

                    <button
                      className="productos-btn productos-btn-danger"
                      onClick={() => eliminarInsumoReceta(item.id)}
                    >
                      Quitar
                    </button>
                  </div>
                ))
              )}
            </div>

            <div className="productos-modal-actions">
              <button
                className="productos-btn productos-btn-light"
                onClick={() => setModalReceta(false)}
              >
                Cerrar
              </button>
            </div>
          </div>
        </div>
      )}

      {modalDesactivar && (
        <div className="productos-modal-backdrop">
          <div className="productos-modal productos-modal-sm">
            <div className="productos-modal-header">
              <div>
                <h2>Desactivar producto</h2>
                <p>El producto dejará de aparecer para la venta.</p>
              </div>

              <button
                className="productos-modal-close"
                onClick={() => setModalDesactivar(null)}
              >
                ×
              </button>
            </div>

            <div className="productos-confirm-box">
              <strong>{modalDesactivar.nombre}</strong>
              <span>Esta acción no borra el historial.</span>
            </div>

            <div className="productos-modal-actions">
              <button
                className="productos-btn productos-btn-light"
                onClick={() => setModalDesactivar(null)}
              >
                Cancelar
              </button>

              <button
                className="productos-btn productos-btn-danger"
                onClick={desactivarProducto}
                disabled={guardando}
              >
                {guardando ? "Procesando..." : "Desactivar"}
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
