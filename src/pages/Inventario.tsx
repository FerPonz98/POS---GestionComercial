import { useEffect, useMemo, useRef, useState, type ChangeEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./Inventario.css";

type ModalCatalogo = "categorias" | "unidades" | "transformaciones" | null;

type InventarioItem = {
  id?: number | null;
  nombre: string;
  descripcion: string | null;
  codigo: string | null;
  codigo_barras: string | null;
  categoria: string | null;

  unidad: string;
  unidad_compra?: string | null;
  contenido_por_unidad?: number | null;
  unidad_contenido?: string | null;
  unidad_principal?: string | null;

  stock_actual: number;
  stock_minimo: number;
  imagen: string | null;
  estado?: string | null;
};

type InventarioCompra = {
  id?: number | null;
  inventario_item_id: number;
  cantidad_compra: number;
  unidad_compra: string;
  contenido_por_unidad: number;
  unidad_contenido: string;
  costo_compra: number;
  stock_agregado: number;
  fecha_compra: string;
  observacion?: string | null;
  estado?: string | null;
};

type FormCompraInventario = {
  cantidad_compra: number;
  costo_compra: number;
  fecha_compra: string;
  observacion: string;
};

type ConfiguracionNegocio = {
  moneda: string;
};

type CategoriaCatalogo = {
  id: number;
  nombre: string;
  descripcion?: string | null;
  estado?: string | null;
};

type UnidadCatalogo = {
  id: number;
  nombre: string;
  abreviatura?: string | null;
  tipo?: string | null;
  estado?: string | null;
};

type ConversionUnidad = {
  id: number;
  unidad_origen_id: number;
  unidad_origen_nombre: string;
  unidad_origen_abreviatura: string;
  unidad_destino_id: number;
  unidad_destino_nombre: string;
  unidad_destino_abreviatura: string;
  factor_conversion: number;
};

type ConversionPayload = {
  id: number | null;
  unidad_origen_id: number;
  unidad_destino_id: number;
  factor_conversion: number;
};

const itemInicial: InventarioItem = {
  id: null,
  nombre: "",
  descripcion: "",
  codigo: "",
  codigo_barras: "",
  categoria: "",
  unidad: "bolsa",
  unidad_compra: "bolsa",
  contenido_por_unidad: 1,
  unidad_contenido: "kg",
  unidad_principal: "kg",
  stock_actual: 0,
  stock_minimo: 1,
  imagen: null,
  estado: "activo",
};

const compraInicial: FormCompraInventario = {
  cantidad_compra: 1,
  costo_compra: 0,
  fecha_compra: new Date().toISOString().slice(0, 10),
  observacion: "",
};

function Inventario() {
  const inputImagenRef = useRef<HTMLInputElement | null>(null);

  const [items, setItems] = useState<InventarioItem[]>([]);
  const [formulario, setFormulario] = useState<InventarioItem>(itemInicial);

  const [busqueda, setBusqueda] = useState("");
  const [cargando, setCargando] = useState(true);
  const [guardando, setGuardando] = useState(false);
  const [mensaje, setMensaje] = useState("");
  const [mensajeCatalogo, setMensajeCatalogo] = useState("");
  const [imagenNombre, setImagenNombre] = useState("");
  const [modalAbierto, setModalAbierto] = useState(false);
  const [moneda, setMoneda] = useState("Bs");

  const [modalCatalogo, setModalCatalogo] = useState<ModalCatalogo>(null);
  const [categorias, setCategorias] = useState<CategoriaCatalogo[]>([]);
  const [unidades, setUnidades] = useState<UnidadCatalogo[]>([]);
  const [conversiones, setConversiones] = useState<ConversionUnidad[]>([]);

  const [formCategoria, setFormCategoria] = useState({
    id: null as number | null,
    nombre: "",
    descripcion: "",
  });

  const [formUnidad, setFormUnidad] = useState({
    id: null as number | null,
    nombre: "",
    abreviatura: "",
    tipo: "Cantidad",
  });

  const [formConversion, setFormConversion] = useState({
    id: null as number | null,
    unidad_origen_id: "",
    unidad_destino_id: "",
    factor_conversion: "",
  });

  const [itemAEliminar, setItemAEliminar] = useState<InventarioItem | null>(
    null,
  );

  const [itemDetalle, setItemDetalle] = useState<InventarioItem | null>(null);
  const [comprasDetalle, setComprasDetalle] = useState<InventarioCompra[]>([]);
  const [cargandoCompras, setCargandoCompras] = useState(false);
  const [guardandoCompra, setGuardandoCompra] = useState(false);
  const [mensajeDetalle, setMensajeDetalle] = useState("");
  const [formCompra, setFormCompra] =
    useState<FormCompraInventario>(compraInicial);

  const [compraEditandoId, setCompraEditandoId] = useState<number | null>(null);
  const [compraAEliminar, setCompraAEliminar] =
    useState<InventarioCompra | null>(null);

  function fechaHoy() {
    return new Date().toISOString().slice(0, 10);
  }

  function redondear2(valor: number) {
    return Number(Number(valor || 0).toFixed(2));
  }

  function limpiarTexto(valor?: string | null) {
    return String(valor || "").trim();
  }

  function unidadSegura(valor?: string | null, fallback = "unidad") {
    const limpio = limpiarTexto(valor);
    return limpio || fallback;
  }

  function esUnidadDePresentacion(valor?: string | null) {
    const unidad = String(valor || "")
      .trim()
      .toLowerCase();

    return [
      "bolsa",
      "caja",
      "paquete",
      "paq",
      "botella",
      "bot",
      "bidon",
      "bidón",
      "porcion",
      "porción",
      "porc",
    ].includes(unidad);
  }

  function esUnidadDeContenido(valor?: string | null) {
    const unidad = String(valor || "")
      .trim()
      .toLowerCase();

    return [
      "unidad",
      "unid",
      "kg",
      "g",
      "mg",
      "l",
      "lt",
      "litro",
      "litros",
      "ml",
      "mililitro",
      "mililitros",
    ].includes(unidad);
  }

  function presentacionDe(item: InventarioItem) {
    return unidadSegura(item.unidad_compra || item.unidad, "unidad");
  }

  function unidadContenidoDe(item: InventarioItem) {
    const presentacion = presentacionDe(item);

    const unidadContenido = unidadSegura(
      item.unidad_contenido || item.unidad_principal,
      "kg",
    );

    if (
      esUnidadDePresentacion(unidadContenido) &&
      unidadContenido.toLowerCase() === presentacion.toLowerCase()
    ) {
      return "kg";
    }

    if (!esUnidadDeContenido(unidadContenido)) {
      return "kg";
    }

    return unidadContenido;
  }

  function contenidoPorPresentacionDe(item: InventarioItem) {
    const valor = Number(item.contenido_por_unidad || 1);
    return valor > 0 ? valor : 1;
  }

  async function cargarItems() {
    try {
      setCargando(true);
      setMensaje("");

      const data = await invoke<InventarioItem[]>("listar_inventario_items");

      const normalizados: InventarioItem[] = (data || []).map((item) => {
        const presentacion = unidadSegura(item.unidad_compra || item.unidad);
        const unidadContenido = unidadContenidoDe({
          ...item,
          unidad: presentacion,
          unidad_compra: presentacion,
        });

        return {
          id: item.id ?? null,
          nombre: item.nombre || "",
          descripcion: item.descripcion || "",
          codigo: item.codigo || "",
          codigo_barras: item.codigo_barras || "",
          categoria: item.categoria || "",

          unidad: presentacion,
          unidad_compra: presentacion,
          contenido_por_unidad: redondear2(
            Number(item.contenido_por_unidad ?? 1),
          ),
          unidad_contenido: unidadContenido,
          unidad_principal: unidadContenido,

          stock_actual: redondear2(Number(item.stock_actual ?? 0)),
          stock_minimo: redondear2(Number(item.stock_minimo ?? 0)),
          imagen: item.imagen || null,
          estado: item.estado || "activo",
        };
      });

      setItems(normalizados);
      return normalizados;
    } catch (error) {
      console.error("Error cargando inventario:", error);
      setMensaje(`No se pudo cargar el inventario: ${String(error)}`);
      return [];
    } finally {
      setCargando(false);
    }
  }

  async function cargarConfiguracion() {
    try {
      const data = await invoke<ConfiguracionNegocio>(
        "obtener_configuracion_negocio",
      );
      setMoneda(data?.moneda || "Bs");
    } catch (error) {
      console.error("No se pudo cargar la moneda:", error);
      setMoneda("Bs");
    }
  }

  async function cargarCatalogos() {
    try {
      const [cats, unids] = await Promise.all([
        invoke<CategoriaCatalogo[]>("listar_categorias"),
        invoke<UnidadCatalogo[]>("listar_unidades"),
      ]);

      setCategorias(cats || []);
      setUnidades(unids || []);

      try {
        const convs = await invoke<ConversionUnidad[]>(
          "listar_conversiones_unidades",
        );
        setConversiones(convs || []);
      } catch (error) {
        console.warn("No se pudieron cargar transformaciones:", error);
        setConversiones([]);
      }
    } catch (error) {
      console.error("No se pudieron cargar categorías/unidades:", error);
    }
  }

  useEffect(() => {
    cargarItems();
    cargarConfiguracion();
    cargarCatalogos();
  }, []);

  useEffect(() => {
    if (!mensaje) return;

    const timer = window.setTimeout(() => {
      setMensaje("");
    }, 5000);

    return () => window.clearTimeout(timer);
  }, [mensaje]);

  useEffect(() => {
    if (!mensajeCatalogo) return;

    const timer = window.setTimeout(() => {
      setMensajeCatalogo("");
    }, 5000);

    return () => window.clearTimeout(timer);
  }, [mensajeCatalogo]);

  useEffect(() => {
    if (!mensajeDetalle) return;

    const timer = window.setTimeout(() => {
      setMensajeDetalle("");
    }, 5000);

    return () => window.clearTimeout(timer);
  }, [mensajeDetalle]);

  function actualizarCampo<K extends keyof InventarioItem>(
    campo: K,
    valor: InventarioItem[K],
  ) {
    setFormulario((actual) => ({
      ...actual,
      [campo]: valor,
    }));
  }

  function actualizarPresentacion(valor: string) {
    setFormulario((actual) => {
      const unidadContenidoActual = unidadSegura(
        actual.unidad_contenido || actual.unidad_principal,
        "kg",
      );

      const unidadContenidoCorregida = esUnidadDePresentacion(
        unidadContenidoActual,
      )
        ? "kg"
        : unidadContenidoActual;

      return {
        ...actual,
        unidad: valor,
        unidad_compra: valor,
        unidad_contenido: unidadContenidoCorregida,
        unidad_principal: unidadContenidoCorregida,
      };
    });
  }

  function actualizarUnidadContenido(valor: string) {
    if (esUnidadDePresentacion(valor)) {
      setMensaje(
        "La unidad del contenido debe ser kg, g, L, ml o unidad. No puede ser bolsa, caja o botella.",
      );
      return;
    }

    setFormulario((actual) => ({
      ...actual,
      unidad_contenido: valor,
      unidad_principal: valor,
    }));
  }

  function abrirNuevoItem() {
    setFormulario({
      ...itemInicial,
      unidad: "bolsa",
      unidad_compra: "bolsa",
      contenido_por_unidad: 1,
      unidad_contenido: "kg",
      unidad_principal: "kg",
      stock_actual: 0,
      stock_minimo: 1,
    });

    setImagenNombre("");

    if (inputImagenRef.current) {
      inputImagenRef.current.value = "";
    }

    setModalAbierto(true);
    setMensaje("");
  }

  function cerrarModal() {
    setModalAbierto(false);
    setFormulario(itemInicial);
    setImagenNombre("");

    if (inputImagenRef.current) {
      inputImagenRef.current.value = "";
    }
  }

  function abrirCatalogo(tipo: ModalCatalogo) {
    setModalCatalogo(tipo);
    setMensaje("");
    setMensajeCatalogo("");
    cargarCatalogos();
  }

  function cerrarCatalogo() {
    setModalCatalogo(null);
    setMensajeCatalogo("");

    setFormCategoria({
      id: null,
      nombre: "",
      descripcion: "",
    });

    setFormUnidad({
      id: null,
      nombre: "",
      abreviatura: "",
      tipo: "Cantidad",
    });

    setFormConversion({
      id: null,
      unidad_origen_id: "",
      unidad_destino_id: "",
      factor_conversion: "",
    });
  }

  function seleccionarImagen(event: ChangeEvent<HTMLInputElement>) {
    const archivo = event.target.files?.[0];

    if (!archivo) return;

    const tiposPermitidos = [
      "image/png",
      "image/jpeg",
      "image/jpg",
      "image/webp",
    ];
    const maximoBytes = 2 * 1024 * 1024;

    if (!tiposPermitidos.includes(archivo.type)) {
      setMensaje("La imagen debe ser PNG, JPG o WEBP.");
      event.target.value = "";
      return;
    }

    if (archivo.size > maximoBytes) {
      setMensaje("La imagen no debe superar los 2 MB.");
      event.target.value = "";
      return;
    }

    const lector = new FileReader();

    lector.onload = () => {
      actualizarCampo("imagen", String(lector.result || ""));
      setImagenNombre(archivo.name);
      setMensaje("Imagen cargada. Presiona Guardar.");
    };

    lector.onerror = () => {
      setMensaje("No se pudo leer la imagen.");
    };

    lector.readAsDataURL(archivo);
  }

  function editarItem(item: InventarioItem) {
    const presentacion = presentacionDe(item);
    const unidadContenido = unidadContenidoDe(item);

    setFormulario({
      id: item.id,
      nombre: item.nombre || "",
      descripcion: item.descripcion || "",
      codigo: item.codigo || "",
      codigo_barras: item.codigo_barras || "",
      categoria: item.categoria || "",

      unidad: presentacion,
      unidad_compra: presentacion,
      contenido_por_unidad: contenidoPorPresentacionDe(item),
      unidad_contenido: unidadContenido,
      unidad_principal: unidadContenido,

      stock_actual: Number(item.stock_actual || 0),
      stock_minimo: Number(item.stock_minimo || 0),
      imagen: item.imagen || null,
      estado: item.estado || "activo",
    });

    setImagenNombre(item.imagen ? "Imagen guardada" : "");
    setModalAbierto(true);
    setMensaje("");
  }

  async function guardarItem() {
    try {
      setGuardando(true);
      setMensaje("");

      const nombre = formulario.nombre.trim();

      if (!nombre) {
        setMensaje("El nombre del producto es obligatorio.");
        return;
      }

      const presentacion = unidadSegura(
        formulario.unidad_compra || formulario.unidad,
        "unidad",
      );

      const contenidoPorPresentacion = redondear2(
        Number(formulario.contenido_por_unidad || 0),
      );

      if (contenidoPorPresentacion <= 0) {
        setMensaje("El contenido por presentación debe ser mayor a cero.");
        return;
      }

      const unidadContenido = unidadContenidoDe({
        ...formulario,
        unidad: presentacion,
        unidad_compra: presentacion,
      });

      const payload: InventarioItem = {
        id: formulario.id || null,
        nombre,
        descripcion: limpiarTexto(formulario.descripcion) || null,
        codigo: limpiarTexto(formulario.codigo) || null,
        codigo_barras: limpiarTexto(formulario.codigo_barras) || null,
        categoria: limpiarTexto(formulario.categoria) || null,

        unidad: presentacion,
        unidad_compra: presentacion,
        contenido_por_unidad: contenidoPorPresentacion,
        unidad_contenido: unidadContenido,
        unidad_principal: unidadContenido,

        stock_actual: redondear2(Number(formulario.stock_actual || 0)),
        stock_minimo: redondear2(Number(formulario.stock_minimo || 0)),
        imagen: formulario.imagen || null,
        estado: "activo",
      };

      const respuesta = await invoke<string>("guardar_inventario_item", {
        item: payload,
      });

      setMensaje(respuesta || "Producto guardado correctamente.");
      cerrarModal();
      await cargarItems();
    } catch (error) {
      console.error("Error guardando inventario:", error);
      setMensaje(`No se pudo guardar: ${String(error)}`);
    } finally {
      setGuardando(false);
    }
  }

  function solicitarEliminarItem(item: InventarioItem) {
    setItemAEliminar(item);
    setMensaje("");
  }

  async function confirmarEliminarItem() {
    if (!itemAEliminar?.id) return;

    const id = itemAEliminar.id;
    setItemAEliminar(null);

    try {
      setMensaje("");

      const respuesta = await invoke<string>("desactivar_inventario_item", {
        id,
      });

      setMensaje(respuesta || "Producto desactivado correctamente.");
      await cargarItems();
    } catch (error) {
      console.error("Error desactivando ítem:", error);
      setMensaje(`No se pudo borrar: ${String(error)}`);
    }
  }

  function estadoStock(item: InventarioItem) {
    if (item.stock_actual <= 0) return "sin-stock";
    if (item.stock_actual <= item.stock_minimo) return "bajo";
    return "normal";
  }

  async function abrirDetalleItem(item: InventarioItem) {
    setItemDetalle(item);
    setComprasDetalle([]);
    setMensajeDetalle("");
    setCompraEditandoId(null);
    setCompraAEliminar(null);

    setFormCompra({
      ...compraInicial,
      fecha_compra: fechaHoy(),
    });

    if (!item.id) return;

    await cargarComprasItem(item.id);
  }

  function cerrarDetalleItem() {
    setItemDetalle(null);
    setComprasDetalle([]);
    setMensajeDetalle("");
    setCompraEditandoId(null);
    setCompraAEliminar(null);

    setFormCompra({
      ...compraInicial,
      fecha_compra: fechaHoy(),
    });
  }

  async function cargarComprasItem(itemId: number) {
    try {
      setCargandoCompras(true);
      setMensajeDetalle("");

      const data = await invoke<InventarioCompra[]>(
        "listar_compras_inventario_item",
        {
          itemId,
        },
      );

      const normalizadas: InventarioCompra[] = (data || []).map((compra) => ({
        id: compra.id ?? null,
        inventario_item_id: Number(compra.inventario_item_id || itemId),
        cantidad_compra: redondear2(Number(compra.cantidad_compra || 0)),
        unidad_compra: unidadSegura(compra.unidad_compra, "unidad"),
        contenido_por_unidad: redondear2(
          Number(compra.contenido_por_unidad || 1),
        ),
        unidad_contenido: unidadSegura(compra.unidad_contenido, "unidad"),
        costo_compra: redondear2(Number(compra.costo_compra || 0)),
        stock_agregado: redondear2(Number(compra.stock_agregado || 0)),
        fecha_compra: compra.fecha_compra || "",
        observacion: compra.observacion || "",
        estado: compra.estado || "activo",
      }));

      setComprasDetalle(normalizadas);
    } catch (error) {
      console.error("Error cargando compras:", error);
      setMensajeDetalle(`No se pudieron cargar las compras: ${String(error)}`);
    } finally {
      setCargandoCompras(false);
    }
  }

  function actualizarFormCompra<K extends keyof FormCompraInventario>(
    campo: K,
    valor: FormCompraInventario[K],
  ) {
    setFormCompra((actual) => ({
      ...actual,
      [campo]: valor,
    }));
  }

  function cancelarEdicionCompra() {
    setCompraEditandoId(null);
    setCompraAEliminar(null);

    setFormCompra({
      ...compraInicial,
      fecha_compra: fechaHoy(),
    });

    setMensajeDetalle("");
  }

  function editarCompra(compra: InventarioCompra) {
    setCompraAEliminar(null);
    setCompraEditandoId(compra.id || null);

    setFormCompra({
      cantidad_compra: redondear2(Number(compra.cantidad_compra || 1)),
      costo_compra: redondear2(Number(compra.costo_compra || 0)),
      fecha_compra: compra.fecha_compra
        ? compra.fecha_compra.slice(0, 10)
        : fechaHoy(),
      observacion: compra.observacion || "",
    });

    setMensajeDetalle("Editando compra seleccionada. Guarda los cambios.");
  }

  function solicitarEliminarCompra(compra: InventarioCompra) {
    setCompraAEliminar(compra);
    setMensajeDetalle("");
  }

  async function confirmarEliminarCompra() {
    if (!itemDetalle?.id || !compraAEliminar?.id) return;

    const compraId = compraAEliminar.id;
    const itemId = itemDetalle.id;

    setCompraAEliminar(null);

    try {
      setGuardandoCompra(true);
      setMensajeDetalle("");

      const respuesta = await invoke<string>("eliminar_compra_inventario", {
        id: compraId,
        inventarioItemId: itemId,
      });

      setMensajeDetalle(respuesta || "Compra eliminada correctamente.");

      setCompraEditandoId(null);
      setFormCompra({
        ...compraInicial,
        fecha_compra: fechaHoy(),
      });

      await cargarComprasItem(itemId);
      const itemsActualizados = await cargarItems();

      const actualizado = itemsActualizados.find((item) => item.id === itemId);

      if (actualizado) {
        setItemDetalle(actualizado);
      }
    } catch (error) {
      console.error("Error eliminando compra:", error);
      setMensajeDetalle(`No se pudo eliminar la compra: ${String(error)}`);
    } finally {
      setGuardandoCompra(false);
    }
  }

  async function registrarCompraInventario() {
    if (!itemDetalle?.id) return;

    try {
      setGuardandoCompra(true);
      setMensajeDetalle("");

      const cantidadCompra = redondear2(
        Number(formCompra.cantidad_compra || 0),
      );

      if (cantidadCompra <= 0) {
        setMensajeDetalle("La cantidad comprada debe ser mayor a cero.");
        return;
      }

      const costoCompra = redondear2(Number(formCompra.costo_compra || 0));
      const presentacion = presentacionDe(itemDetalle);
      const contenidoPorPresentacion = contenidoPorPresentacionDe(itemDetalle);
      const unidadContenido = unidadContenidoDe(itemDetalle);

      const payload = {
        id: compraEditandoId,
        inventario_item_id: itemDetalle.id,
        cantidad_compra: cantidadCompra,
        unidad_compra: presentacion,
        contenido_por_unidad: contenidoPorPresentacion,
        unidad_contenido: unidadContenido,
        costo_compra: costoCompra,
        stock_agregado: cantidadCompra,
        fecha_compra: formCompra.fecha_compra || fechaHoy(),
        observacion: formCompra.observacion.trim() || null,
      };

      const comando = compraEditandoId
        ? "actualizar_compra_inventario"
        : "registrar_compra_inventario";

      const respuesta = await invoke<string>(comando, {
        compra: payload,
      });

      setMensajeDetalle(
        respuesta ||
          (compraEditandoId
            ? "Compra actualizada correctamente."
            : "Compra registrada correctamente."),
      );

      setCompraEditandoId(null);

      setFormCompra({
        ...compraInicial,
        fecha_compra: fechaHoy(),
      });

      await cargarComprasItem(itemDetalle.id);
      const itemsActualizados = await cargarItems();

      const actualizado = itemsActualizados.find(
        (item) => item.id === itemDetalle.id,
      );

      if (actualizado) {
        setItemDetalle(actualizado);
      }
    } catch (error) {
      console.error("Error guardando compra:", error);
      setMensajeDetalle(`No se pudo guardar la compra: ${String(error)}`);
    } finally {
      setGuardandoCompra(false);
    }
  }

  function editarCategoria(categoria: CategoriaCatalogo) {
    setFormCategoria({
      id: categoria.id,
      nombre: categoria.nombre || "",
      descripcion: categoria.descripcion || "",
    });
  }

  async function guardarCategoria() {
    try {
      const nombre = formCategoria.nombre.trim();

      if (!nombre) {
        setMensajeCatalogo("El nombre de la categoría es obligatorio.");
        return;
      }

      if (formCategoria.id) {
        await invoke<string>("actualizar_categoria", {
          id: formCategoria.id,
          nombre,
          descripcion: formCategoria.descripcion.trim(),
        });

        setMensajeCatalogo("Categoría actualizada correctamente.");
      } else {
        await invoke<string>("crear_categoria", {
          nombre,
          descripcion: formCategoria.descripcion.trim(),
        });

        setMensajeCatalogo("Categoría creada correctamente.");
      }

      setFormCategoria({
        id: null,
        nombre: "",
        descripcion: "",
      });

      await cargarCatalogos();
    } catch (error) {
      setMensajeCatalogo(`No se pudo guardar la categoría: ${String(error)}`);
    }
  }

  async function desactivarCategoria(id: number) {
    try {
      await invoke<string>("desactivar_categoria", { id });
      setMensajeCatalogo("Categoría desactivada correctamente.");
      await cargarCatalogos();
    } catch (error) {
      setMensajeCatalogo(
        `No se pudo desactivar la categoría: ${String(error)}`,
      );
    }
  }

  function editarUnidad(unidad: UnidadCatalogo) {
    setFormUnidad({
      id: unidad.id,
      nombre: unidad.nombre || "",
      abreviatura: unidad.abreviatura || "",
      tipo: unidad.tipo || "Cantidad",
    });
  }

  async function guardarUnidad() {
    try {
      const nombre = formUnidad.nombre.trim();
      const abreviatura = formUnidad.abreviatura.trim();

      if (!nombre) {
        setMensajeCatalogo("El nombre de la unidad es obligatorio.");
        return;
      }

      if (!abreviatura) {
        setMensajeCatalogo("La abreviatura de la unidad es obligatoria.");
        return;
      }

      if (formUnidad.id) {
        await invoke<string>("actualizar_unidad", {
          id: formUnidad.id,
          nombre,
          abreviatura,
          tipo: formUnidad.tipo,
        });

        setMensajeCatalogo("Unidad actualizada correctamente.");
      } else {
        await invoke<string>("crear_unidad", {
          nombre,
          abreviatura,
          tipo: formUnidad.tipo,
        });

        setMensajeCatalogo("Unidad creada correctamente.");
      }

      setFormUnidad({
        id: null,
        nombre: "",
        abreviatura: "",
        tipo: "Cantidad",
      });

      await cargarCatalogos();
    } catch (error) {
      setMensajeCatalogo(`No se pudo guardar la unidad: ${String(error)}`);
    }
  }

  async function desactivarUnidad(id: number) {
    try {
      await invoke<string>("desactivar_unidad", { id });
      setMensajeCatalogo("Unidad desactivada correctamente.");
      await cargarCatalogos();
    } catch (error) {
      setMensajeCatalogo(`No se pudo desactivar la unidad: ${String(error)}`);
    }
  }

  function editarConversion(conversion: ConversionUnidad) {
    setFormConversion({
      id: conversion.id,
      unidad_origen_id: String(conversion.unidad_origen_id),
      unidad_destino_id: String(conversion.unidad_destino_id),
      factor_conversion: String(conversion.factor_conversion),
    });
  }

  async function guardarConversion() {
    try {
      const origenId = Number(formConversion.unidad_origen_id);
      const destinoId = Number(formConversion.unidad_destino_id);
      const factor = Number(formConversion.factor_conversion);

      if (!origenId || !destinoId) {
        setMensajeCatalogo("Selecciona unidad origen y unidad destino.");
        return;
      }

      if (origenId === destinoId) {
        setMensajeCatalogo("La unidad origen y destino no pueden ser iguales.");
        return;
      }

      if (!factor || factor <= 0) {
        setMensajeCatalogo("El factor de conversión debe ser mayor a cero.");
        return;
      }

      const origen = unidades.find((unidad) => unidad.id === origenId);
      const destino = unidades.find((unidad) => unidad.id === destinoId);

      if (
        origen &&
        destino &&
        String(origen.tipo || "Cantidad").toLowerCase() !==
          String(destino.tipo || "Cantidad").toLowerCase()
      ) {
        setMensajeCatalogo(
          "Solo puedes transformar unidades del mismo tipo: Cantidad con Cantidad, Peso con Peso o Volumen con Volumen.",
        );
        return;
      }

      const conversion: ConversionPayload = {
        id: formConversion.id,
        unidad_origen_id: origenId,
        unidad_destino_id: destinoId,
        factor_conversion: factor,
      };

      await invoke<string>("guardar_conversion_unidad", {
        conversion,
      });

      setMensajeCatalogo("Transformación guardada correctamente.");

      setFormConversion({
        id: null,
        unidad_origen_id: "",
        unidad_destino_id: "",
        factor_conversion: "",
      });

      await cargarCatalogos();
    } catch (error) {
      setMensajeCatalogo(
        `No se pudo guardar la transformación: ${String(error)}`,
      );
    }
  }

  async function eliminarConversion(id: number) {
    try {
      await invoke<string>("eliminar_conversion_unidad", { id });
      setMensajeCatalogo("Transformación eliminada correctamente.");
      await cargarCatalogos();
    } catch (error) {
      setMensajeCatalogo(
        `No se pudo eliminar la transformación: ${String(error)}`,
      );
    }
  }

  const resumen = useMemo(() => {
    const total = items.length;
    const bajo = items.filter((item) => estadoStock(item) === "bajo").length;
    const sinStock = items.filter(
      (item) => estadoStock(item) === "sin-stock",
    ).length;

    const stockTotal = items.reduce(
      (totalActual, item) => totalActual + Number(item.stock_actual || 0),
      0,
    );

    return {
      total,
      bajo,
      sinStock,
      stockTotal,
    };
  }, [items]);

  const itemsFiltrados = useMemo(() => {
    const texto = busqueda.trim().toLowerCase();

    if (!texto) return items;

    return items.filter((item) => {
      return (
        item.nombre.toLowerCase().includes(texto) ||
        String(item.codigo || "")
          .toLowerCase()
          .includes(texto) ||
        String(item.codigo_barras || "")
          .toLowerCase()
          .includes(texto) ||
        String(item.categoria || "")
          .toLowerCase()
          .includes(texto)
      );
    });
  }, [items, busqueda]);

  const categoriasActivas = useMemo(() => {
    return categorias.filter(
      (categoria) => String(categoria.estado || "activo") === "activo",
    );
  }, [categorias]);

  const unidadesActivas = useMemo(() => {
    return unidades.filter(
      (unidad) => String(unidad.estado || "activo") === "activo",
    );
  }, [unidades]);

  const unidadesPresentacionActivas = useMemo(() => {
    const permitidas = [
      "unidad",
      "unid",
      "bolsa",
      "caja",
      "paquete",
      "paq",
      "botella",
      "bot",
      "bidon",
      "bidón",
      "porción",
      "porcion",
      "porc",
    ];

    return unidadesActivas.filter((unidad) => {
      const nombre = String(unidad.nombre || "")
        .trim()
        .toLowerCase();
      const abreviatura = String(unidad.abreviatura || "")
        .trim()
        .toLowerCase();
      const tipo = String(unidad.tipo || "")
        .trim()
        .toLowerCase();

      return (
        tipo === "cantidad" ||
        permitidas.includes(nombre) ||
        permitidas.includes(abreviatura)
      );
    });
  }, [unidadesActivas]);

  const unidadesContenidoActivas = useMemo(() => {
    return unidadesActivas.filter((unidad) => {
      const nombre = String(unidad.nombre || "")
        .trim()
        .toLowerCase();
      const abreviatura = String(unidad.abreviatura || "")
        .trim()
        .toLowerCase();
      const tipo = String(unidad.tipo || "")
        .trim()
        .toLowerCase();

      const esUnidadBase =
        nombre === "unidad" ||
        abreviatura === "unid" ||
        abreviatura === "unidad";

      return esUnidadBase || tipo === "peso" || tipo === "volumen";
    });
  }, [unidadesActivas]);

  const unidadOrigenSeleccionada = useMemo(() => {
    return unidades.find(
      (unidad) => unidad.id === Number(formConversion.unidad_origen_id),
    );
  }, [unidades, formConversion.unidad_origen_id]);

  const unidadDestinoSeleccionada = useMemo(() => {
    return unidades.find(
      (unidad) => unidad.id === Number(formConversion.unidad_destino_id),
    );
  }, [unidades, formConversion.unidad_destino_id]);

  const unidadesDestinoCompatibles = useMemo(() => {
    if (!unidadOrigenSeleccionada) return unidadesActivas;

    return unidadesActivas.filter(
      (unidad) =>
        String(unidad.tipo || "Cantidad").toLowerCase() ===
        String(unidadOrigenSeleccionada.tipo || "Cantidad").toLowerCase(),
    );
  }, [unidadesActivas, unidadOrigenSeleccionada]);

  const totalComprasDetalle = useMemo(() => {
    return comprasDetalle.reduce(
      (total, compra) => total + Number(compra.costo_compra || 0),
      0,
    );
  }, [comprasDetalle]);

  const contenidoTotalCompraActual = useMemo(() => {
    if (!itemDetalle) return 0;

    return redondear2(
      Number(formCompra.cantidad_compra || 0) *
        contenidoPorPresentacionDe(itemDetalle),
    );
  }, [formCompra.cantidad_compra, itemDetalle]);

  function nombreUnidad(unidad: string) {
    const unidadEncontrada = unidades.find(
      (item) =>
        String(item.abreviatura || "").toLowerCase() ===
          String(unidad || "").toLowerCase() ||
        String(item.nombre || "").toLowerCase() ===
          String(unidad || "").toLowerCase(),
    );

    if (unidadEncontrada) {
      return unidadEncontrada.abreviatura || unidadEncontrada.nombre;
    }

    const unidadesBase: Record<string, string> = {
      unidad: "unid",
      unid: "unid",
      kg: "kg",
      g: "g",
      mg: "mg",
      l: "L",
      lt: "L",
      litro: "L",
      litros: "L",
      L: "L",
      ml: "ml",
      mililitro: "ml",
      mililitros: "ml",
      caja: "caja",
      cajas: "caja",
      paquete: "paquete",
      paquetes: "paquete",
      paq: "paq",
      bolsa: "bolsa",
      bolsas: "bolsa",
      botella: "botella",
      botellas: "botella",
      bot: "botella",
      bidon: "bidón",
      bidón: "bidón",
      bidones: "bidón",
      porción: "porción",
      porcion: "porción",
      porc: "porción",
    };

    return unidadesBase[unidad] || unidad || "unid";
  }

  function pluralUnidad(unidad: string, cantidad: number) {
    const nombre = nombreUnidad(unidad);
    if (Number(cantidad) === 1) return nombre;

    const base = nombre.toLowerCase();

    if (["unid", "kg", "g", "mg", "l", "ml"].includes(base)) {
      return nombre;
    }

    if (base.endsWith("s")) return nombre;
    return `${nombre}s`;
  }

  function pasoPorUnidad(unidad: string) {
    const unidadNormalizada = String(unidad || "").toLowerCase();

    const unidadesEnteras = [
      "unidad",
      "unid",
      "caja",
      "paquete",
      "paq",
      "bolsa",
      "botella",
      "bot",
      "bidon",
      "bidón",
      "porción",
      "porcion",
      "porc",
    ];

    if (unidadesEnteras.includes(unidadNormalizada)) {
      return "1";
    }

    return "0.01";
  }

  function unidadExisteEnCatalogo(valor: string) {
    const texto = String(valor || "")
      .trim()
      .toLowerCase();

    return unidadesActivas.some((unidad) => {
      const abreviatura = String(unidad.abreviatura || unidad.nombre)
        .trim()
        .toLowerCase();
      const nombre = String(unidad.nombre || "")
        .trim()
        .toLowerCase();

      return abreviatura === texto || nombre === texto;
    });
  }

  function obtenerNombreUnidadPorId(id: string) {
    const unidad = unidades.find((item) => item.id === Number(id));
    if (!unidad) return "destino";
    return unidad.abreviatura || unidad.nombre;
  }

  function formatearEnteroO2(valor: number) {
    const numero = Number(valor || 0);

    if (Number.isInteger(numero)) {
      return String(numero);
    }

    return numero.toFixed(2);
  }

  function formatearFecha(fecha: string) {
    if (!fecha) return "Sin fecha";

    try {
      const soloFecha = fecha.slice(0, 10);
      const [anio, mes, dia] = soloFecha.split("-");
      if (!anio || !mes || !dia) return fecha;
      return `${dia}/${mes}/${anio}`;
    } catch {
      return fecha;
    }
  }

  function descripcionPresentacion(item: InventarioItem) {
    const presentacion = presentacionDe(item);
    const contenido = contenidoPorPresentacionDe(item);
    const unidadContenido = unidadContenidoDe(item);

    return `1 ${nombreUnidad(presentacion)} contiene ${formatearEnteroO2(
      contenido,
    )} ${nombreUnidad(unidadContenido)}`;
  }

  return (
    <section className="inventario-page">
      <header className="inventario-header">
        <div>
          <span className="inventario-kicker">Inventario</span>
          <h1>Insumos y mercadería</h1>
          <p>Crea productos con presentación, contenido, imagen y compras.</p>
        </div>

        <div className="inventario-header-actions">
          <button
            type="button"
            className="inventario-btn-primary"
            onClick={abrirNuevoItem}
          >
            Nuevo producto
          </button>

          <button
            type="button"
            className="inventario-btn-catalogo"
            onClick={() => abrirCatalogo("categorias")}
          >
            Categorías
          </button>

          <button
            type="button"
            className="inventario-btn-catalogo"
            onClick={() => abrirCatalogo("unidades")}
          >
            Unidades
          </button>

          <button
            type="button"
            className="inventario-btn-catalogo inventario-btn-transformacion"
            onClick={() => abrirCatalogo("transformaciones")}
          >
            Transformaciones
          </button>
        </div>
      </header>

      <section className="inventario-resumen">
        <article className="inventario-card">
          <span>Ítems</span>
          <strong>{resumen.total}</strong>
          <p>Activos en inventario</p>
        </article>

        <article className="inventario-card">
          <span>Stock bajo</span>
          <strong>{resumen.bajo}</strong>
          <p>Requieren reposición</p>
        </article>

        <article className="inventario-card">
          <span>Sin stock</span>
          <strong>{resumen.sinStock}</strong>
          <p>No disponibles</p>
        </article>

        <article className="inventario-card">
          <span>Stock total</span>
          <strong>{resumen.stockTotal.toFixed(2)}</strong>
          <p>Presentaciones acumuladas</p>
        </article>
      </section>

      <section className="inventario-panel">
        <div className="inventario-panel-header">
          <div>
            <h2>Inventario registrado</h2>
            <p>Productos base con presentación, contenido y compras.</p>
          </div>

          <div className="inventario-filtros">
            <input
              value={busqueda}
              placeholder="Buscar por nombre, código o barras..."
              onChange={(e) => setBusqueda(e.target.value)}
            />

            <button type="button" onClick={cargarItems} disabled={cargando}>
              {cargando ? "Cargando..." : "Actualizar"}
            </button>
          </div>
        </div>

        {mensaje && <p className="inventario-mensaje-panel">{mensaje}</p>}

        {cargando ? (
          <div className="inventario-empty">
            <div>
              <h3>Cargando inventario...</h3>
              <p>Espera un momento.</p>
            </div>
          </div>
        ) : itemsFiltrados.length === 0 ? (
          <div className="inventario-empty">
            <div>
              <h3>No hay ítems registrados</h3>
              <p>Crea tu primer producto de inventario para empezar.</p>
            </div>
          </div>
        ) : (
          <div className="inventario-list">
            {itemsFiltrados.map((item) => {
              const estado = estadoStock(item);
              const presentacion = presentacionDe(item);

              return (
                <article
                  className={`inventario-item-card inventario-item-card--${estado}`}
                  key={item.id}
                >
                  <div className="inventario-item-image">
                    {item.imagen ? (
                      <img src={item.imagen} alt={item.nombre} />
                    ) : (
                      <span>IMG</span>
                    )}
                  </div>

                  <div className="inventario-item-info">
                    <div className="inventario-item-title">
                      <div>
                        <h3>{item.nombre}</h3>
                        <p>{item.categoria || "Sin categoría"}</p>
                        {item.codigo_barras && (
                          <p>Código barras: {item.codigo_barras}</p>
                        )}
                      </div>

                      <span className={`inventario-status ${estado}`}>
                        {estado === "normal"
                          ? "Normal"
                          : estado === "bajo"
                            ? "Stock bajo"
                            : "Sin stock"}
                      </span>
                    </div>

                    <div className="inventario-stock-principal">
                      <span>Stock actual</span>

                      <strong>
                        {formatearEnteroO2(Number(item.stock_actual || 0))}
                        <small>
                          {pluralUnidad(
                            presentacion,
                            Number(item.stock_actual || 0),
                          )}
                        </small>
                      </strong>

                      <p className="inventario-stock-compra">
                        {descripcionPresentacion(item)}
                        <br />
                        Stock mínimo:{" "}
                        {formatearEnteroO2(Number(item.stock_minimo || 0))}{" "}
                        {pluralUnidad(
                          presentacion,
                          Number(item.stock_minimo || 0),
                        )}
                      </p>
                    </div>

                    <div className="inventario-item-actions">
                      <button
                        type="button"
                        onClick={() => abrirDetalleItem(item)}
                      >
                        Detalles
                      </button>

                      <button type="button" onClick={() => editarItem(item)}>
                        Editar
                      </button>

                      <button
                        type="button"
                        className="danger"
                        onClick={() => solicitarEliminarItem(item)}
                      >
                        Borrar
                      </button>
                    </div>
                  </div>
                </article>
              );
            })}
          </div>
        )}
      </section>

      {itemDetalle && (
        <div className="inventario-modal-overlay">
          <section className="inventario-catalogo-modal">
            <div className="inventario-modal-header">
              <div>
                <span className="inventario-kicker">Detalles</span>
                <h2>{itemDetalle.nombre}</h2>
                <p>
                  Datos del producto, presentación, contenido e historial de
                  compras.
                </p>
              </div>

              <button
                type="button"
                className="inventario-modal-close"
                onClick={cerrarDetalleItem}
              >
                Cerrar
              </button>
            </div>

            <div className="inventario-catalogo-body">
              <div className="inventario-catalogo-form">
                <h3>Datos del producto</h3>

                <div className="inventario-grid">
                  <div className="inventario-field">
                    <span>Nombre</span>
                    <div className="inventario-input-unit">
                      <strong>{itemDetalle.nombre}</strong>
                    </div>
                  </div>

                  <div className="inventario-field">
                    <span>Categoría</span>
                    <div className="inventario-input-unit">
                      <strong>
                        {itemDetalle.categoria || "Sin categoría"}
                      </strong>
                    </div>
                  </div>

                  <div className="inventario-field">
                    <span>Código interno</span>
                    <div className="inventario-input-unit">
                      <strong>{itemDetalle.codigo || "Sin código"}</strong>
                    </div>
                  </div>

                  <div className="inventario-field">
                    <span>Código de barras</span>
                    <div className="inventario-input-unit">
                      <strong>
                        {itemDetalle.codigo_barras || "Sin código de barras"}
                      </strong>
                    </div>
                  </div>

                  <div className="inventario-field">
                    <span>Presentación</span>
                    <div className="inventario-input-unit">
                      <strong>
                        {nombreUnidad(presentacionDe(itemDetalle))}
                      </strong>
                    </div>
                  </div>

                  <div className="inventario-field">
                    <span>Contenido por presentación</span>
                    <div className="inventario-input-unit">
                      <strong>
                        {formatearEnteroO2(
                          contenidoPorPresentacionDe(itemDetalle),
                        )}{" "}
                        {nombreUnidad(unidadContenidoDe(itemDetalle))}
                      </strong>
                    </div>
                  </div>

                  <div className="inventario-field">
                    <span>Stock actual</span>
                    <div className="inventario-input-unit">
                      <strong>
                        {formatearEnteroO2(
                          Number(itemDetalle.stock_actual || 0),
                        )}{" "}
                        {pluralUnidad(
                          presentacionDe(itemDetalle),
                          Number(itemDetalle.stock_actual || 0),
                        )}
                      </strong>
                    </div>
                  </div>

                  <div className="inventario-field">
                    <span>Stock mínimo</span>
                    <div className="inventario-input-unit">
                      <strong>
                        {formatearEnteroO2(
                          Number(itemDetalle.stock_minimo || 0),
                        )}{" "}
                        {pluralUnidad(
                          presentacionDe(itemDetalle),
                          Number(itemDetalle.stock_minimo || 0),
                        )}
                      </strong>
                    </div>
                  </div>

                  <div className="inventario-field inventario-field-full">
                    <span>Descripción</span>
                    <div className="inventario-input-unit">
                      <strong>
                        {itemDetalle.descripcion || "Sin descripción"}
                      </strong>
                    </div>
                  </div>
                </div>

                <h3>
                  {compraEditandoId
                    ? "Editar compra registrada"
                    : "Registrar nueva compra"}
                </h3>

                <div className="inventario-grid">
                  <label className="inventario-field">
                    <span>Cantidad comprada</span>
                    <div className="inventario-input-unit">
                      <input
                        type="number"
                        min="0"
                        step={pasoPorUnidad(presentacionDe(itemDetalle))}
                        value={formCompra.cantidad_compra}
                        onChange={(e) =>
                          actualizarFormCompra(
                            "cantidad_compra",
                            Number(e.target.value),
                          )
                        }
                      />
                      <strong>
                        {pluralUnidad(
                          presentacionDe(itemDetalle),
                          Number(formCompra.cantidad_compra || 0),
                        )}
                      </strong>
                    </div>
                  </label>

                  <div className="inventario-field">
                    <span>Presentación configurada</span>
                    <div className="inventario-input-unit">
                      <strong>{descripcionPresentacion(itemDetalle)}</strong>
                    </div>
                  </div>

                  <div className="inventario-field">
                    <span>Contenido total agregado</span>
                    <div className="inventario-input-unit">
                      <strong>
                        {formatearEnteroO2(contenidoTotalCompraActual)}{" "}
                        {nombreUnidad(unidadContenidoDe(itemDetalle))}
                      </strong>
                    </div>
                  </div>

                  <label className="inventario-field">
                    <span>Costo de esta compra</span>
                    <div className="inventario-input-unit">
                      <input
                        type="number"
                        min="0"
                        step="0.01"
                        value={formCompra.costo_compra}
                        onChange={(e) =>
                          actualizarFormCompra(
                            "costo_compra",
                            Number(e.target.value),
                          )
                        }
                      />
                      <strong>{moneda}</strong>
                    </div>
                  </label>

                  <label className="inventario-field">
                    <span>Fecha de compra</span>
                    <input
                      type="date"
                      value={formCompra.fecha_compra}
                      onChange={(e) =>
                        actualizarFormCompra("fecha_compra", e.target.value)
                      }
                    />
                  </label>

                  <label className="inventario-field inventario-field-full">
                    <span>Observación</span>
                    <input
                      value={formCompra.observacion}
                      placeholder="Ej. Compra proveedor, factura, promoción..."
                      onChange={(e) =>
                        actualizarFormCompra("observacion", e.target.value)
                      }
                    />
                  </label>
                </div>

                <div className="inventario-form-actions">
                  {compraEditandoId && (
                    <button
                      type="button"
                      className="inventario-btn-light"
                      onClick={cancelarEdicionCompra}
                    >
                      Cancelar edición
                    </button>
                  )}

                  {!compraEditandoId && (
                    <button
                      type="button"
                      className="inventario-btn-light"
                      onClick={() =>
                        setFormCompra({
                          ...compraInicial,
                          fecha_compra: fechaHoy(),
                        })
                      }
                    >
                      Limpiar
                    </button>
                  )}

                  <button
                    type="button"
                    className="inventario-btn-primary"
                    onClick={registrarCompraInventario}
                    disabled={guardandoCompra}
                  >
                    {guardandoCompra
                      ? "Guardando..."
                      : compraEditandoId
                        ? "Guardar edición"
                        : "Registrar compra"}
                  </button>
                </div>

                {mensajeDetalle && (
                  <p className="inventario-mensaje">{mensajeDetalle}</p>
                )}
              </div>

              <div className="inventario-catalogo-list">
                <div className="inventario-catalogo-card">
                  <div>
                    <h3>Resumen de compras</h3>
                    <p>
                      Compras registradas: {comprasDetalle.length}
                      <br />
                      Total invertido registrado: {moneda}{" "}
                      {totalComprasDetalle.toFixed(2)}
                    </p>
                  </div>
                </div>

                {cargandoCompras ? (
                  <div className="inventario-empty">
                    <div>
                      <h3>Cargando compras...</h3>
                      <p>Espera un momento.</p>
                    </div>
                  </div>
                ) : comprasDetalle.length === 0 ? (
                  <div className="inventario-empty">
                    <div>
                      <h3>No hay compras registradas</h3>
                      <p>Registra una compra para aumentar el stock.</p>
                    </div>
                  </div>
                ) : (
                  comprasDetalle.map((compra) => (
                    <article
                      key={compra.id}
                      className="inventario-catalogo-card inventario-transformacion-card"
                    >
                      <div className="inventario-transformacion-card-main">
                        <h3>
                          {formatearEnteroO2(compra.cantidad_compra)}{" "}
                          {pluralUnidad(
                            compra.unidad_compra,
                            compra.cantidad_compra,
                          )}
                        </h3>

                        <p>
                          Cada {nombreUnidad(compra.unidad_compra)} contiene{" "}
                          {formatearEnteroO2(compra.contenido_por_unidad)}{" "}
                          {nombreUnidad(compra.unidad_contenido)}
                          <br />
                          Contenido total:{" "}
                          {formatearEnteroO2(
                            Number(compra.cantidad_compra || 0) *
                              Number(compra.contenido_por_unidad || 1),
                          )}{" "}
                          {nombreUnidad(compra.unidad_contenido)}
                          <br />
                          Costo: {moneda}{" "}
                          {Number(compra.costo_compra || 0).toFixed(2)}
                          <br />
                          Fecha: {formatearFecha(compra.fecha_compra)}
                          {compra.observacion && (
                            <>
                              <br />
                              Nota: {compra.observacion}
                            </>
                          )}
                        </p>
                      </div>

                      <div className="inventario-catalogo-actions">
                        <button
                          type="button"
                          onClick={() => editarCompra(compra)}
                        >
                          Editar
                        </button>

                        <button
                          type="button"
                          className="danger"
                          onClick={() => solicitarEliminarCompra(compra)}
                        >
                          Eliminar
                        </button>
                      </div>
                    </article>
                  ))
                )}
              </div>
            </div>
          </section>
        </div>
      )}

      {compraAEliminar && (
        <div className="inventario-modal-overlay">
          <section className="inventario-modal inventario-confirm-modal">
            <div className="inventario-modal-header">
              <div>
                <span className="inventario-kicker">Confirmar</span>
                <h2>Eliminar compra</h2>
                <p>
                  Se eliminará la compra de{" "}
                  {formatearEnteroO2(compraAEliminar.cantidad_compra)}{" "}
                  {pluralUnidad(
                    compraAEliminar.unidad_compra,
                    compraAEliminar.cantidad_compra,
                  )}
                  . El stock del producto debe descontarse automáticamente.
                </p>
              </div>
            </div>

            <div className="inventario-form-actions">
              <button
                type="button"
                className="inventario-btn-light"
                onClick={() => setCompraAEliminar(null)}
              >
                Cancelar
              </button>

              <button
                type="button"
                className="inventario-btn-primary danger"
                onClick={confirmarEliminarCompra}
                disabled={guardandoCompra}
              >
                {guardandoCompra ? "Eliminando..." : "Sí, eliminar"}
              </button>
            </div>
          </section>
        </div>
      )}

      {itemAEliminar && (
        <div className="inventario-modal-overlay">
          <section className="inventario-modal inventario-confirm-modal">
            <div className="inventario-modal-header">
              <div>
                <span className="inventario-kicker">Confirmar</span>
                <h2>Borrar producto</h2>
                <p>
                  El producto "{itemAEliminar.nombre}" se desactivará del
                  inventario. No se eliminará del historial.
                </p>
              </div>
            </div>

            <div className="inventario-form-actions">
              <button
                type="button"
                className="inventario-btn-light"
                onClick={() => setItemAEliminar(null)}
              >
                Cancelar
              </button>

              <button
                type="button"
                className="inventario-btn-primary danger"
                onClick={confirmarEliminarItem}
              >
                Sí, borrar
              </button>
            </div>
          </section>
        </div>
      )}

      {modalAbierto && (
        <div className="inventario-modal-overlay">
          <section className="inventario-modal">
            <div className="inventario-modal-header">
              <div>
                <span className="inventario-kicker">
                  {formulario.id ? "Editar producto" : "Nuevo producto"}
                </span>

                <h2>
                  {formulario.id
                    ? "Editar producto de inventario"
                    : "Crear producto de inventario"}
                </h2>
                <p>
                  Define cómo viene el producto y qué contiene cada
                  presentación.
                </p>
              </div>

              <button
                type="button"
                className="inventario-modal-close"
                onClick={cerrarModal}
              >
                Cerrar
              </button>
            </div>

            <div className="inventario-form-layout">
              <div className="inventario-image-area">
                <button
                  type="button"
                  className={`inventario-image-box inventario-image-main-button ${
                    formulario.imagen ? "has-image" : ""
                  }`}
                  onClick={() => inputImagenRef.current?.click()}
                >
                  {formulario.imagen ? (
                    <>
                      <img src={formulario.imagen} alt="Imagen del producto" />
                      <span className="inventario-image-overlay">
                        Cambiar imagen
                      </span>
                    </>
                  ) : (
                    <span className="inventario-image-placeholder-button">
                      Buscar imagen
                    </span>
                  )}
                </button>

                <p className="inventario-image-help">
                  Imagen recomendada: 800 x 800 px. PNG, JPG o WEBP. Máximo 2
                  MB.
                </p>
              </div>

              <div className="inventario-form-fields">
                <input
                  ref={inputImagenRef}
                  type="file"
                  accept="image/png,image/jpeg,image/jpg,image/webp"
                  className="inventario-hidden-input"
                  onChange={seleccionarImagen}
                />

                <div className="inventario-grid">
                  <label className="inventario-field inventario-field-full">
                    <span>Nombre</span>
                    <input
                      value={formulario.nombre}
                      placeholder="Ej. Azúcar Blanca, Coca Cola 2L"
                      onChange={(e) =>
                        actualizarCampo("nombre", e.target.value)
                      }
                    />
                  </label>

                  <label className="inventario-field">
                    <span>Código interno</span>
                    <input
                      value={formulario.codigo || ""}
                      placeholder="Ej. AB"
                      onChange={(e) =>
                        actualizarCampo("codigo", e.target.value)
                      }
                    />
                  </label>

                  <label className="inventario-field">
                    <span>Código de barras</span>
                    <input
                      value={formulario.codigo_barras || ""}
                      placeholder="Escanea o escribe el código"
                      onChange={(e) =>
                        actualizarCampo("codigo_barras", e.target.value)
                      }
                    />
                  </label>

                  <label className="inventario-field">
                    <span>Categoría</span>
                    <select
                      value={formulario.categoria || ""}
                      onChange={(e) =>
                        actualizarCampo("categoria", e.target.value)
                      }
                    >
                      <option value="">Sin categoría</option>
                      {categoriasActivas.map((categoria) => (
                        <option key={categoria.id} value={categoria.nombre}>
                          {categoria.nombre}
                        </option>
                      ))}
                    </select>
                  </label>

                  <label className="inventario-field">
                    <span>Presentación del producto</span>
                    <select
                      value={formulario.unidad_compra || formulario.unidad}
                      onChange={(e) => actualizarPresentacion(e.target.value)}
                    >
                      {unidadesPresentacionActivas.length > 0 ? (
                        <>
                          {!unidadExisteEnCatalogo(
                            formulario.unidad_compra || formulario.unidad,
                          ) && (
                            <option
                              value={
                                formulario.unidad_compra || formulario.unidad
                              }
                            >
                              {nombreUnidad(
                                formulario.unidad_compra || formulario.unidad,
                              )}
                            </option>
                          )}

                          {unidadesPresentacionActivas.map((unidad) => (
                            <option
                              key={unidad.id}
                              value={unidad.abreviatura || unidad.nombre}
                            >
                              {unidad.nombre} (
                              {unidad.abreviatura || unidad.nombre})
                            </option>
                          ))}
                        </>
                      ) : (
                        <>
                          <option value="unidad">Unidad</option>
                          <option value="bolsa">Bolsa</option>
                          <option value="caja">Caja</option>
                          <option value="paquete">Paquete</option>
                          <option value="botella">Botella</option>
                          <option value="bidon">Bidón</option>
                        </>
                      )}
                    </select>
                  </label>

                  <label className="inventario-field">
                    <span>Contenido por presentación</span>
                    <div className="inventario-input-unit">
                      <input
                        type="number"
                        min="0"
                        step="0.01"
                        value={formulario.contenido_por_unidad || 1}
                        onChange={(e) =>
                          actualizarCampo(
                            "contenido_por_unidad",
                            Number(e.target.value),
                          )
                        }
                      />
                      <strong>
                        {nombreUnidad(unidadContenidoDe(formulario))}
                      </strong>
                    </div>
                  </label>

                  <label className="inventario-field">
                    <span>Unidad del contenido</span>
                    <select
                      value={unidadContenidoDe(formulario)}
                      onChange={(e) =>
                        actualizarUnidadContenido(e.target.value)
                      }
                    >
                      {unidadesContenidoActivas.length > 0 ? (
                        unidadesContenidoActivas.map((unidad) => (
                          <option
                            key={unidad.id}
                            value={unidad.abreviatura || unidad.nombre}
                          >
                            {unidad.nombre} (
                            {unidad.abreviatura || unidad.nombre})
                          </option>
                        ))
                      ) : (
                        <>
                          <option value="unidad">Unidad</option>
                          <option value="kg">Kilogramo</option>
                          <option value="g">Gramo</option>
                          <option value="mg">Miligramo</option>
                          <option value="L">Litro</option>
                          <option value="ml">Mililitro</option>
                        </>
                      )}
                    </select>
                  </label>

                  <label className="inventario-field">
                    <span>Stock mínimo</span>
                    <div className="inventario-input-unit">
                      <input
                        type="number"
                        min="0"
                        step={pasoPorUnidad(
                          formulario.unidad_compra || formulario.unidad,
                        )}
                        value={formulario.stock_minimo}
                        onChange={(e) =>
                          actualizarCampo(
                            "stock_minimo",
                            Number(e.target.value),
                          )
                        }
                      />
                      <strong>
                        {pluralUnidad(
                          formulario.unidad_compra || formulario.unidad,
                          Number(formulario.stock_minimo || 0),
                        )}
                      </strong>
                    </div>
                  </label>

                  {formulario.id && (
                    <label className="inventario-field">
                      <span>Stock actual</span>
                      <div className="inventario-input-unit">
                        <input
                          type="number"
                          min="0"
                          step={pasoPorUnidad(
                            formulario.unidad_compra || formulario.unidad,
                          )}
                          value={formulario.stock_actual}
                          onChange={(e) =>
                            actualizarCampo(
                              "stock_actual",
                              Number(e.target.value),
                            )
                          }
                        />
                        <strong>
                          {pluralUnidad(
                            formulario.unidad_compra || formulario.unidad,
                            Number(formulario.stock_actual || 0),
                          )}
                        </strong>
                      </div>
                    </label>
                  )}

                  <div className="inventario-field inventario-field-full">
                    <span>Vista previa</span>
                    <div className="inventario-input-unit">
                      <strong>
                        1{" "}
                        {nombreUnidad(
                          formulario.unidad_compra || formulario.unidad,
                        )}{" "}
                        contiene{" "}
                        {formatearEnteroO2(
                          Number(formulario.contenido_por_unidad || 0),
                        )}{" "}
                        {nombreUnidad(unidadContenidoDe(formulario))}
                      </strong>
                    </div>
                  </div>

                  <label className="inventario-field inventario-field-full">
                    <span>Descripción</span>
                    <input
                      value={formulario.descripcion || ""}
                      placeholder="Detalle opcional"
                      onChange={(e) =>
                        actualizarCampo("descripcion", e.target.value)
                      }
                    />
                  </label>
                </div>

                <div className="inventario-form-actions">
                  <button
                    type="button"
                    className="inventario-btn-light"
                    onClick={cerrarModal}
                  >
                    Cancelar
                  </button>

                  <button
                    type="button"
                    className="inventario-btn-primary"
                    onClick={guardarItem}
                    disabled={guardando}
                  >
                    {guardando
                      ? "Guardando..."
                      : formulario.id
                        ? "Guardar cambios"
                        : "Crear producto"}
                  </button>
                </div>

                {imagenNombre && (
                  <p className="inventario-image-name">{imagenNombre}</p>
                )}

                {mensaje && <p className="inventario-mensaje">{mensaje}</p>}
              </div>
            </div>
          </section>
        </div>
      )}

      {modalCatalogo && (
        <div className="inventario-modal-overlay">
          <section className="inventario-catalogo-modal">
            <div className="inventario-modal-header">
              <div>
                <h2>
                  {modalCatalogo === "categorias" && "Categorías"}
                  {modalCatalogo === "unidades" && "Unidades"}
                  {modalCatalogo === "transformaciones" && "Transformaciones"}
                </h2>
                <p>
                  Administra categorías, unidades de medida y transformaciones.
                </p>
              </div>

              <button
                type="button"
                className="inventario-modal-close"
                onClick={cerrarCatalogo}
              >
                Cerrar
              </button>
            </div>

            <div className="inventario-catalogo-tabs">
              <button
                type="button"
                className={modalCatalogo === "categorias" ? "activo" : ""}
                onClick={() => setModalCatalogo("categorias")}
              >
                Categorías
              </button>

              <button
                type="button"
                className={modalCatalogo === "unidades" ? "activo" : ""}
                onClick={() => setModalCatalogo("unidades")}
              >
                Unidades
              </button>

              <button
                type="button"
                className={modalCatalogo === "transformaciones" ? "activo" : ""}
                onClick={() => setModalCatalogo("transformaciones")}
              >
                Transformaciones
              </button>
            </div>

            {modalCatalogo === "categorias" && (
              <div className="inventario-catalogo-body">
                <div className="inventario-catalogo-form">
                  <h3>
                    {formCategoria.id ? "Editar categoría" : "Nueva categoría"}
                  </h3>

                  <div className="inventario-grid">
                    <label className="inventario-field">
                      <span>Nombre</span>
                      <input
                        value={formCategoria.nombre}
                        placeholder="Ej. Bebidas"
                        onChange={(e) =>
                          setFormCategoria((actual) => ({
                            ...actual,
                            nombre: e.target.value,
                          }))
                        }
                      />
                    </label>

                    <label className="inventario-field">
                      <span>Descripción</span>
                      <input
                        value={formCategoria.descripcion}
                        placeholder="Ej. Productos líquidos"
                        onChange={(e) =>
                          setFormCategoria((actual) => ({
                            ...actual,
                            descripcion: e.target.value,
                          }))
                        }
                      />
                    </label>
                  </div>

                  <div className="inventario-form-actions">
                    <button
                      type="button"
                      className="inventario-btn-light"
                      onClick={() =>
                        setFormCategoria({
                          id: null,
                          nombre: "",
                          descripcion: "",
                        })
                      }
                    >
                      Limpiar
                    </button>

                    <button
                      type="button"
                      className="inventario-btn-primary"
                      onClick={guardarCategoria}
                    >
                      {formCategoria.id ? "Guardar cambios" : "Crear categoría"}
                    </button>
                  </div>
                </div>

                <div className="inventario-catalogo-list">
                  {categorias.length === 0 ? (
                    <div className="inventario-empty inventario-empty-compact">
                      <div>
                        <h3>No hay categorías</h3>
                        <p>Crea la primera categoría del inventario.</p>
                      </div>
                    </div>
                  ) : (
                    categorias.map((categoria) => (
                      <article
                        key={categoria.id}
                        className="inventario-catalogo-card"
                      >
                        <div>
                          <h3>{categoria.nombre}</h3>
                          <p>{categoria.descripcion || "Sin descripción"}</p>
                          <span className="inventario-chip">
                            {categoria.estado || "activo"}
                          </span>
                        </div>

                        <div className="inventario-catalogo-actions">
                          <button
                            type="button"
                            onClick={() => editarCategoria(categoria)}
                          >
                            Editar
                          </button>

                          {(categoria.estado || "activo") === "activo" && (
                            <button
                              type="button"
                              className="danger"
                              onClick={() => desactivarCategoria(categoria.id)}
                            >
                              Desactivar
                            </button>
                          )}
                        </div>
                      </article>
                    ))
                  )}
                </div>
              </div>
            )}

            {modalCatalogo === "unidades" && (
              <div className="inventario-catalogo-body">
                <div className="inventario-catalogo-form">
                  <h3>{formUnidad.id ? "Editar unidad" : "Nueva unidad"}</h3>

                  <div className="inventario-grid">
                    <label className="inventario-field">
                      <span>Nombre</span>
                      <input
                        value={formUnidad.nombre}
                        placeholder="Ej. Kilogramo"
                        onChange={(e) =>
                          setFormUnidad((actual) => ({
                            ...actual,
                            nombre: e.target.value,
                          }))
                        }
                      />
                    </label>

                    <label className="inventario-field">
                      <span>Abreviatura</span>
                      <input
                        value={formUnidad.abreviatura}
                        placeholder="Ej. kg"
                        onChange={(e) =>
                          setFormUnidad((actual) => ({
                            ...actual,
                            abreviatura: e.target.value,
                          }))
                        }
                      />
                    </label>

                    <label className="inventario-field">
                      <span>Tipo</span>
                      <select
                        value={formUnidad.tipo}
                        onChange={(e) =>
                          setFormUnidad((actual) => ({
                            ...actual,
                            tipo: e.target.value,
                          }))
                        }
                      >
                        <option value="Cantidad">Cantidad</option>
                        <option value="Peso">Peso</option>
                        <option value="Volumen">Volumen</option>
                      </select>
                    </label>
                  </div>

                  <div className="inventario-form-actions">
                    <button
                      type="button"
                      className="inventario-btn-light"
                      onClick={() =>
                        setFormUnidad({
                          id: null,
                          nombre: "",
                          abreviatura: "",
                          tipo: "Cantidad",
                        })
                      }
                    >
                      Limpiar
                    </button>

                    <button
                      type="button"
                      className="inventario-btn-primary"
                      onClick={guardarUnidad}
                    >
                      {formUnidad.id ? "Guardar cambios" : "Crear unidad"}
                    </button>
                  </div>
                </div>

                <div className="inventario-catalogo-list">
                  {unidades.length === 0 ? (
                    <div className="inventario-empty inventario-empty-compact">
                      <div>
                        <h3>No hay unidades</h3>
                        <p>Crea unidades como bolsa, botella, kg, g, L o ml.</p>
                      </div>
                    </div>
                  ) : (
                    unidades.map((unidad) => (
                      <article
                        key={unidad.id}
                        className="inventario-catalogo-card"
                      >
                        <div>
                          <h3>
                            {unidad.nombre}{" "}
                            <small>
                              ({unidad.abreviatura || unidad.nombre})
                            </small>
                          </h3>
                          <p>Tipo: {unidad.tipo || "Cantidad"}</p>
                          <span className="inventario-chip">
                            {unidad.estado || "activo"}
                          </span>
                        </div>

                        <div className="inventario-catalogo-actions">
                          <button
                            type="button"
                            onClick={() => editarUnidad(unidad)}
                          >
                            Editar
                          </button>

                          {(unidad.estado || "activo") === "activo" && (
                            <button
                              type="button"
                              className="danger"
                              onClick={() => desactivarUnidad(unidad.id)}
                            >
                              Desactivar
                            </button>
                          )}
                        </div>
                      </article>
                    ))
                  )}
                </div>
              </div>
            )}

            {modalCatalogo === "transformaciones" && (
              <div className="inventario-catalogo-body inventario-catalogo-body--transformaciones">
                <div className="inventario-catalogo-form inventario-transformacion-form">
                  <div className="inventario-transformacion-hero">
                    <h3>
                      {formConversion.id
                        ? "Editar transformación"
                        : "Nueva transformación"}
                    </h3>
                    <p>
                      Define equivalencias entre unidades del mismo tipo.
                      Ejemplo: 1 kg = 1000 g o 1 L = 1000 ml.
                    </p>
                  </div>

                  <div className="inventario-grid">
                    <label className="inventario-field">
                      <span>Unidad origen</span>
                      <select
                        value={formConversion.unidad_origen_id}
                        onChange={(e) =>
                          setFormConversion((actual) => ({
                            ...actual,
                            unidad_origen_id: e.target.value,
                            unidad_destino_id: "",
                          }))
                        }
                      >
                        <option value="">Seleccionar</option>
                        {unidadesActivas.map((unidad) => (
                          <option key={unidad.id} value={unidad.id}>
                            {unidad.nombre} (
                            {unidad.abreviatura || unidad.nombre}) -{" "}
                            {unidad.tipo || "Cantidad"}
                          </option>
                        ))}
                      </select>
                    </label>

                    <label className="inventario-field">
                      <span>Unidad destino</span>
                      <select
                        value={formConversion.unidad_destino_id}
                        onChange={(e) =>
                          setFormConversion((actual) => ({
                            ...actual,
                            unidad_destino_id: e.target.value,
                          }))
                        }
                      >
                        <option value="">Seleccionar</option>
                        {unidadesDestinoCompatibles.map((unidad) => (
                          <option key={unidad.id} value={unidad.id}>
                            {unidad.nombre} (
                            {unidad.abreviatura || unidad.nombre}) -{" "}
                            {unidad.tipo || "Cantidad"}
                          </option>
                        ))}
                      </select>
                    </label>

                    <label className="inventario-field inventario-field-full">
                      <span>Factor de conversión</span>
                      <input
                        type="number"
                        min="0"
                        step="0.01"
                        value={formConversion.factor_conversion}
                        placeholder="Ej. 1000"
                        onChange={(e) =>
                          setFormConversion((actual) => ({
                            ...actual,
                            factor_conversion: e.target.value,
                          }))
                        }
                      />
                    </label>
                  </div>

                  <div className="inventario-transformacion-preview">
                    <div>
                      <span>Origen</span>
                      <strong>
                        1 {unidadOrigenSeleccionada?.abreviatura || "origen"}
                      </strong>
                    </div>

                    <div className="inventario-transformacion-equals">=</div>

                    <div>
                      <span>Destino</span>
                      <strong>
                        {formConversion.factor_conversion || "0"}{" "}
                        {unidadDestinoSeleccionada?.abreviatura || "destino"}
                      </strong>
                    </div>
                  </div>

                  <div className="inventario-transformacion-tip">
                    <strong>Solo unidades compatibles</strong>
                    <small>
                      Peso con peso, volumen con volumen y cantidad con
                      cantidad.
                    </small>
                  </div>

                  <div className="inventario-form-actions">
                    <button
                      type="button"
                      className="inventario-btn-light"
                      onClick={() =>
                        setFormConversion({
                          id: null,
                          unidad_origen_id: "",
                          unidad_destino_id: "",
                          factor_conversion: "",
                        })
                      }
                    >
                      Limpiar
                    </button>

                    <button
                      type="button"
                      className="inventario-btn-primary"
                      onClick={guardarConversion}
                    >
                      {formConversion.id
                        ? "Guardar cambios"
                        : "Guardar transformación"}
                    </button>
                  </div>
                </div>

                <div className="inventario-catalogo-list inventario-transformacion-list">
                  <div className="inventario-transformacion-info">
                    <h3>Transformaciones registradas</h3>
                    <p>
                      Estas equivalencias serán usadas para convertir unidades
                      en productos, insumos y recetas.
                    </p>
                  </div>

                  {conversiones.length === 0 ? (
                    <div className="inventario-empty inventario-empty-compact">
                      <div>
                        <h3>No hay transformaciones</h3>
                        <p>Ejemplo: 1 kg = 1000 g.</p>
                      </div>
                    </div>
                  ) : (
                    conversiones.map((conversion) => (
                      <article
                        key={conversion.id}
                        className="inventario-catalogo-card inventario-transformacion-card"
                      >
                        <div className="inventario-transformacion-card-main">
                          <h3>
                            1 {conversion.unidad_origen_abreviatura} ={" "}
                            {conversion.factor_conversion}{" "}
                            {conversion.unidad_destino_abreviatura}
                          </h3>
                          <p>
                            {conversion.unidad_origen_nombre} a{" "}
                            {conversion.unidad_destino_nombre}
                          </p>
                        </div>

                        <div className="inventario-catalogo-actions">
                          <button
                            type="button"
                            onClick={() => editarConversion(conversion)}
                          >
                            Editar
                          </button>

                          <button
                            type="button"
                            className="danger"
                            onClick={() => eliminarConversion(conversion.id)}
                          >
                            Eliminar
                          </button>
                        </div>
                      </article>
                    ))
                  )}
                </div>
              </div>
            )}

            {mensajeCatalogo && (
              <p className="inventario-mensaje">{mensajeCatalogo}</p>
            )}
          </section>
        </div>
      )}
    </section>
  );
}

export default Inventario;
