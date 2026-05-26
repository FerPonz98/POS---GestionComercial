import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import "./Inventario.css";

type InventarioItem = {
  id?: number | null;
  nombre: string;
  descripcion: string | null;
  codigo: string | null;
  categoria: string | null;
  unidad: string;
  costo_compra: number;
  stock_actual: number;
  stock_minimo: number;
  imagen: string | null;
  estado?: string | null;
};

const itemInicial: InventarioItem = {
  id: null,
  nombre: "",
  descripcion: "",
  codigo: "",
  categoria: "",
  unidad: "unidad",
  costo_compra: 0,
  stock_actual: 0,
  stock_minimo: 0,
  imagen: null,
  estado: "activo",
};

function Inventario() {
  const inputImagenRef = useRef<HTMLInputElement | null>(null);

  const [items, setItems] = useState<InventarioItem[]>([]);
  const [formulario, setFormulario] = useState<InventarioItem>(itemInicial);
  const [busqueda, setBusqueda] = useState("");
  const [cargando, setCargando] = useState(true);
  const [guardando, setGuardando] = useState(false);
  const [mensaje, setMensaje] = useState("");
  const [imagenNombre, setImagenNombre] = useState("");
  const [modalAbierto, setModalAbierto] = useState(false);

  async function cargarItems() {
    try {
      setCargando(true);
      setMensaje("");

      const data = await invoke<InventarioItem[]>("listar_inventario_items");

      const normalizados = (data || []).map((item) => ({
        ...item,
        costo_compra: Number(item.costo_compra || 0),
        stock_actual: Number(item.stock_actual || 0),
        stock_minimo: Number(item.stock_minimo || 0),
      }));

      setItems(normalizados);
    } catch (error) {
      console.error("Error cargando inventario:", error);
      setMensaje(`No se pudo cargar el inventario: ${String(error)}`);
    } finally {
      setCargando(false);
    }
  }

  useEffect(() => {
    cargarItems();
  }, []);

  function actualizarCampo<K extends keyof InventarioItem>(
    campo: K,
    valor: InventarioItem[K],
  ) {
    setFormulario((actual) => ({
      ...actual,
      [campo]: valor,
    }));
  }

  function abrirNuevoItem() {
    setFormulario(itemInicial);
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

  function seleccionarImagen(event: React.ChangeEvent<HTMLInputElement>) {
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
    setFormulario({
      id: item.id,
      nombre: item.nombre || "",
      descripcion: item.descripcion || "",
      codigo: item.codigo || "",
      categoria: item.categoria || "",
      unidad: item.unidad || "unidad",
      costo_compra: Number(item.costo_compra || 0),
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

      const payload: InventarioItem = {
        id: formulario.id || null,
        nombre: formulario.nombre.trim(),
        descripcion: formulario.descripcion?.trim() || null,
        codigo: formulario.codigo?.trim() || null,
        categoria: formulario.categoria?.trim() || null,
        unidad: formulario.unidad || "unidad",
        costo_compra: Number(formulario.costo_compra || 0),
        stock_actual: Number(formulario.stock_actual || 0),
        stock_minimo: Number(formulario.stock_minimo || 0),
        imagen: formulario.imagen || null,
        estado: "activo",
      };

      const respuesta = await invoke<string>("guardar_inventario_item", {
        item: payload,
      });

      setMensaje(respuesta || "Ítem guardado correctamente.");
      cerrarModal();
      await cargarItems();
    } catch (error) {
      console.error("Error guardando inventario:", error);
      setMensaje(`No se pudo guardar: ${String(error)}`);
    } finally {
      setGuardando(false);
    }
  }

  async function desactivarItem(id?: number | null) {
    if (!id) return;

    const confirmar = window.confirm(
      "¿Deseas desactivar este ítem del inventario?",
    );
    if (!confirmar) return;

    try {
      setMensaje("");

      const respuesta = await invoke<string>("desactivar_inventario_item", {
        id,
      });

      setMensaje(respuesta || "Ítem desactivado correctamente.");
      await cargarItems();
    } catch (error) {
      console.error("Error desactivando ítem:", error);
      setMensaje(`No se pudo desactivar: ${String(error)}`);
    }
  }

  function estadoStock(item: InventarioItem) {
    if (item.stock_actual <= 0) return "sin-stock";
    if (item.stock_actual <= item.stock_minimo) return "bajo";
    return "normal";
  }

  const resumen = useMemo(() => {
    const total = items.length;
    const bajo = items.filter((item) => estadoStock(item) === "bajo").length;
    const sinStock = items.filter(
      (item) => estadoStock(item) === "sin-stock",
    ).length;

    const valorInventario = items.reduce(
      (totalActual, item) =>
        totalActual +
        Number(item.stock_actual || 0) * Number(item.costo_compra || 0),
      0,
    );

    return {
      total,
      bajo,
      sinStock,
      valorInventario,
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
        String(item.categoria || "")
          .toLowerCase()
          .includes(texto)
      );
    });
  }, [items, busqueda]);

  function nombreUnidad(unidad: string) {
    const unidades: Record<string, string> = {
      unidad: "unid.",
      kg: "kg",
      g: "g",
      mg: "mg",
      l: "L",
      ml: "ml",
      caja: "caja",
      paquete: "paquete",
      botella: "botella",
      porción: "porción",
    };

    return unidades[unidad] || unidad || "unid.";
  }

  function pasoPorUnidad(unidad: string) {
    if (
      unidad === "unidad" ||
      unidad === "caja" ||
      unidad === "paquete" ||
      unidad === "botella"
    ) {
      return "1";
    }

    return "0.01";
  }

  return (
    <section className="inventario-page">
      <header className="inventario-header">
        <div>
          <span className="inventario-kicker">Inventario</span>
          <h1>Insumos y mercadería</h1>
          <p>Crea y controla el stock base del negocio.</p>
        </div>

        <button
          type="button"
          className="inventario-btn-primary"
          onClick={abrirNuevoItem}
        >
          Nuevo ítem
        </button>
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
          <span>Valor estimado</span>
          <strong>Bs {resumen.valorInventario.toFixed(2)}</strong>
          <p>Según costo de compra</p>
        </article>
      </section>

      <section className="inventario-panel">
        <div className="inventario-panel-header">
          <div>
            <h2>Inventario registrado</h2>
            <p>Mercadería e insumos disponibles.</p>
          </div>

          <div className="inventario-filtros">
            <input
              value={busqueda}
              placeholder="Buscar..."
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
              <p>Crea tu primer ítem de inventario para empezar.</p>
            </div>
          </div>
        ) : (
          <div className="inventario-list">
            {itemsFiltrados.map((item) => {
              const estado = estadoStock(item);

              return (
                <article className="inventario-item-card" key={item.id}>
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
                      </div>

                      <span className={`inventario-status ${estado}`}>
                        {estado === "normal"
                          ? "Normal"
                          : estado === "bajo"
                            ? "Stock bajo"
                            : "Sin stock"}
                      </span>
                    </div>

                    <div className="inventario-item-data">
                      <div>
                        <span>Stock</span>
                        <strong>
                          {item.stock_actual} {item.unidad}
                        </strong>
                      </div>

                      <div>
                        <span>Mínimo</span>
                        <strong>
                          {item.stock_minimo} {item.unidad}
                        </strong>
                      </div>

                      <div>
                        <span>Costo</span>
                        <strong>
                          Bs {Number(item.costo_compra || 0).toFixed(2)}
                        </strong>
                      </div>

                      <div>
                        <span>Código</span>
                        <strong>{item.codigo || "Sin código"}</strong>
                      </div>
                    </div>

                    <div className="inventario-item-actions">
                      <button type="button" onClick={() => editarItem(item)}>
                        Editar
                      </button>

                      <button
                        type="button"
                        className="danger"
                        onClick={() => desactivarItem(item.id)}
                      >
                        Desactivar
                      </button>
                    </div>
                  </div>
                </article>
              );
            })}
          </div>
        )}
      </section>

      {modalAbierto && (
        <div className="inventario-modal-overlay">
          <section className="inventario-modal">
            <div className="inventario-modal-header">
              <div>
                <span className="inventario-kicker">
                  {formulario.id ? "Editar insumo" : "Nuevo insumo"}
                </span>

                <h2>
                  {formulario.id
                    ? "Editar ítem de inventario"
                    : "Crear ítem de inventario"}
                </h2>
                <p>Completa los datos del insumo o mercadería base.</p>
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
                      <img src={formulario.imagen} alt="Imagen del ítem" />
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

                {formulario.imagen && (
                  <button
                    type="button"
                    className="inventario-image-remove"
                    onClick={() => {
                      actualizarCampo("imagen", null);
                      setImagenNombre("");

                      if (inputImagenRef.current) {
                        inputImagenRef.current.value = "";
                      }
                    }}
                  >
                    Quitar imagen
                  </button>
                )}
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
                      placeholder="Ej. Leche, pan, azúcar, Coca Cola"
                      onChange={(e) =>
                        actualizarCampo("nombre", e.target.value)
                      }
                    />
                  </label>

                  <label className="inventario-field">
                    <span>Código</span>
                    <input
                      value={formulario.codigo || ""}
                      placeholder="Código interno o barras"
                      onChange={(e) =>
                        actualizarCampo("codigo", e.target.value)
                      }
                    />
                  </label>

                  <label className="inventario-field">
                    <span>Categoría</span>
                    <input
                      value={formulario.categoria || ""}
                      placeholder="Ej. Bebidas, insumos"
                      onChange={(e) =>
                        actualizarCampo("categoria", e.target.value)
                      }
                    />
                  </label>

                  <label className="inventario-field">
                    <span>Unidad</span>
                    <select
                      value={formulario.unidad}
                      onChange={(e) =>
                        actualizarCampo("unidad", e.target.value)
                      }
                    >
                      <option value="unidad">Unidad</option>
                      <option value="kg">Kilogramo</option>
                      <option value="g">Gramo</option>
                      <option value="mg">Miligramo</option>
                      <option value="l">Litro</option>
                      <option value="ml">Mililitro</option>
                      <option value="caja">Caja</option>
                      <option value="paquete">Paquete</option>
                      <option value="botella">Botella</option>
                      <option value="porción">Porción</option>
                    </select>
                  </label>

                  <label className="inventario-field">
                    <span>Costo compra</span>
                    <input
                      type="number"
                      min="0"
                      step="0.01"
                      value={formulario.costo_compra}
                      onChange={(e) =>
                        actualizarCampo("costo_compra", Number(e.target.value))
                      }
                    />
                  </label>

                  <label className="inventario-field">
                    <span>Stock actual</span>

                    <div className="inventario-input-unit">
                      <input
                        type="number"
                        min="0"
                        step={pasoPorUnidad(formulario.unidad)}
                        value={formulario.stock_actual}
                        onChange={(e) =>
                          actualizarCampo(
                            "stock_actual",
                            Number(e.target.value),
                          )
                        }
                      />

                      <strong>{nombreUnidad(formulario.unidad)}</strong>
                    </div>
                  </label>

                  <label className="inventario-field">
                    <span>Stock mínimo</span>

                    <div className="inventario-input-unit">
                      <input
                        type="number"
                        min="0"
                        step={pasoPorUnidad(formulario.unidad)}
                        value={formulario.stock_minimo}
                        onChange={(e) =>
                          actualizarCampo(
                            "stock_minimo",
                            Number(e.target.value),
                          )
                        }
                      />

                      <strong>{nombreUnidad(formulario.unidad)}</strong>
                    </div>
                  </label>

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
                        : "Crear ítem"}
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
    </section>
  );
}

export default Inventario;
