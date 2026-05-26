import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import "./Configuracion.css";

type ConfiguracionNegocio = {
  id?: number;
  nombre_negocio: string;
  direccion: string | null;
  telefono: string | null;
  correo: string | null;
  logo?: string | null;
  moneda: string;
  impuesto: number;
  qr_activo?: number;
  color_principal: string;
  color_secundario: string;
  color_texto: string;
  color_menu_item: string;
  modo_tema: string;
};

const configuracionInicial: ConfiguracionNegocio = {
  nombre_negocio: "Mi Negocio",
  direccion: "",
  telefono: "",
  correo: "",
  logo: null,
  moneda: "Bs",
  impuesto: 0,
  qr_activo: 1,
  color_principal: "#0080ff",
  color_secundario: "#111827",
  color_texto: "#ffffff",
  color_menu_item: "#1e293b",
  modo_tema: "claro",
};

function Configuracion() {
  const inputLogoRef = useRef<HTMLInputElement | null>(null);

  const [config, setConfig] =
    useState<ConfiguracionNegocio>(configuracionInicial);
  const [cargando, setCargando] = useState(true);
  const [guardando, setGuardando] = useState(false);
  const [mensaje, setMensaje] = useState("");

  const [logoNombre, setLogoNombre] = useState("");
  const [logoTamano, setLogoTamano] = useState("");

  function aplicarTema(data: ConfiguracionNegocio) {
    const principal = data.color_principal || "#0080ff";
    const secundario = data.color_secundario || "#111827";
    const texto = data.color_texto || "#ffffff";
    const menuItem = data.color_menu_item || "#1e293b";

    document.documentElement.style.setProperty(
      "--pos-color-principal",
      principal,
    );
    document.documentElement.style.setProperty(
      "--pos-color-secundario",
      secundario,
    );
    document.documentElement.style.setProperty("--pos-color-menu", secundario);
    document.documentElement.style.setProperty("--pos-color-texto", texto);
    document.documentElement.style.setProperty(
      "--pos-color-menu-item",
      menuItem,
    );
    document.documentElement.setAttribute(
      "data-pos-theme",
      data.modo_tema || "claro",
    );
  }

  function actualizarCampo<K extends keyof ConfiguracionNegocio>(
    campo: K,
    valor: ConfiguracionNegocio[K],
  ) {
    const nuevaConfig = {
      ...config,
      [campo]: valor,
    };

    setConfig(nuevaConfig);

    if (
      campo === "color_principal" ||
      campo === "color_secundario" ||
      campo === "color_texto" ||
      campo === "color_menu_item" ||
      campo === "modo_tema"
    ) {
      aplicarTema(nuevaConfig);
    }
  }

  function formatearTamano(bytes: number) {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  }

  function abrirSelectorLogo() {
    inputLogoRef.current?.click();
  }

  function quitarLogo() {
    actualizarCampo("logo", null);
    setLogoNombre("");
    setLogoTamano("");

    if (inputLogoRef.current) {
      inputLogoRef.current.value = "";
    }

    setMensaje("Logo quitado. Presiona Guardar cambios.");
  }

  function seleccionarLogo(event: React.ChangeEvent<HTMLInputElement>) {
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
      setMensaje("El logo debe ser PNG, JPG o WEBP.");
      event.target.value = "";
      return;
    }

    if (archivo.size > maximoBytes) {
      setMensaje("El logo no debe superar los 2 MB.");
      event.target.value = "";
      return;
    }

    const lector = new FileReader();

    lector.onload = () => {
      const logoBase64 = String(lector.result || "");

      actualizarCampo("logo", logoBase64);
      setLogoNombre(archivo.name);
      setLogoTamano(formatearTamano(archivo.size));
      setMensaje("Logo cargado. Presiona Guardar cambios.");
    };

    lector.onerror = () => {
      setMensaje("No se pudo leer el logo.");
    };

    lector.readAsDataURL(archivo);
  }

  async function cargarConfiguracion() {
    try {
      setCargando(true);
      setMensaje("");

      const data = await invoke<ConfiguracionNegocio>(
        "obtener_configuracion_negocio",
      );

      const configuracionNormalizada: ConfiguracionNegocio = {
        ...configuracionInicial,
        ...data,
        nombre_negocio: data?.nombre_negocio || "Mi Negocio",
        direccion: data?.direccion || "",
        telefono: data?.telefono || "",
        correo: data?.correo || "",
        logo: data?.logo || null,
        moneda: data?.moneda || "Bs",
        impuesto: Number(data?.impuesto || 0),
        qr_activo: Number(data?.qr_activo ?? 1),
        color_principal: data?.color_principal || "#0080ff",
        color_secundario: data?.color_secundario || "#111827",
        color_texto: data?.color_texto || "#ffffff",
        color_menu_item: data?.color_menu_item || "#1e293b",
        modo_tema: data?.modo_tema || "claro",
      };

      setConfig(configuracionNormalizada);
      aplicarTema(configuracionNormalizada);

      if (configuracionNormalizada.logo) {
        setLogoNombre("Logo guardado");
        setLogoTamano("Guardado");
      }
    } catch (error) {
      setMensaje(`No se pudo cargar la configuración: ${String(error)}`);
    } finally {
      setCargando(false);
    }
  }

  async function guardarConfiguracion() {
    try {
      setGuardando(true);
      setMensaje("");

      const payload = {
        nombre_negocio: config.nombre_negocio.trim() || "Mi Negocio",
        direccion: config.direccion?.trim() || null,
        telefono: config.telefono?.trim() || null,
        correo: config.correo?.trim() || null,
        logo: config.logo || null,
        moneda: config.moneda || "Bs",
        impuesto: Number(config.impuesto || 0),
        qr_activo: Number(config.qr_activo ?? 1),
        color_principal: config.color_principal || "#0080ff",
        color_secundario: config.color_secundario || "#111827",
        color_texto: config.color_texto || "#ffffff",
        color_menu_item: config.color_menu_item || "#1e293b",
        modo_tema: config.modo_tema || "claro",
      };

      const respuesta = await invoke<string>("guardar_configuracion_negocio", {
        config: payload,
      });

      aplicarTema({
        ...config,
        ...payload,
      });

      window.dispatchEvent(new Event("pos-configuracion-actualizada"));

      setMensaje(respuesta || "Configuración guardada correctamente.");
    } catch (error) {
      console.error("Error al guardar configuración:", error);
      setMensaje(`No se pudo guardar la configuración: ${String(error)}`);
    } finally {
      setGuardando(false);
    }
  }

  useEffect(() => {
    cargarConfiguracion();
  }, []);

  const iniciales =
    config.nombre_negocio
      ?.split(" ")
      .filter(Boolean)
      .slice(0, 2)
      .map((palabra) => palabra[0])
      .join("")
      .toUpperCase() || "GC";

  const logoSrc = config.logo || "";

  return (
    <section className="config-page-v2">
      <header className="config-hero-v2">
        <div className="config-hero-info">
          <span>Configuración</span>
          <h1>Datos del negocio</h1>
          <p>Personaliza la información principal del sistema.</p>
        </div>

        <button
          type="button"
          className="config-btn-primary"
          onClick={guardarConfiguracion}
          disabled={guardando || cargando}
        >
          {guardando ? "Guardando..." : "Guardar cambios"}
        </button>
      </header>

      {cargando ? (
        <div className="config-loading-v2">
          <div className="config-spinner-v2"></div>
          <p>Cargando configuración...</p>
        </div>
      ) : (
        <div className="config-layout-v2">
          <main className="config-left-v2">
            <section className="config-card-v2">
              <div className="config-card-title-v2">
                <h2>Información general</h2>
                <p>Datos que aparecerán en tickets y reportes.</p>
              </div>

              <div className="config-grid-v2">
                <label className="config-field-v2 config-field-full-v2">
                  <span>Nombre del negocio</span>
                  <input
                    value={config.nombre_negocio}
                    placeholder="Ej. Mi Negocio"
                    onChange={(e) =>
                      actualizarCampo("nombre_negocio", e.target.value)
                    }
                  />
                </label>

                <label className="config-field-v2">
                  <span>Teléfono</span>
                  <input
                    value={config.telefono || ""}
                    placeholder="Ej. 70707070"
                    onChange={(e) =>
                      actualizarCampo("telefono", e.target.value)
                    }
                  />
                </label>

                <label className="config-field-v2">
                  <span>Correo</span>
                  <input
                    type="email"
                    value={config.correo || ""}
                    placeholder="negocio@correo.com"
                    onChange={(e) => actualizarCampo("correo", e.target.value)}
                  />
                </label>

                <label className="config-field-v2 config-field-full-v2">
                  <span>Dirección</span>
                  <input
                    value={config.direccion || ""}
                    placeholder="Dirección del negocio"
                    onChange={(e) =>
                      actualizarCampo("direccion", e.target.value)
                    }
                  />
                </label>
              </div>
            </section>

            <section className="config-card-v2">
              <div className="config-card-title-v2">
                <h2>Ventas y moneda</h2>
                <p>Configuración básica para el punto de venta.</p>
              </div>

              <div className="config-grid-v2 config-grid-three-v2">
                <label className="config-field-v2">
                  <span>Moneda</span>
                  <select
                    value={config.moneda}
                    onChange={(e) => actualizarCampo("moneda", e.target.value)}
                  >
                    <option value="Bs">Bolivianos (Bs)</option>
                    <option value="$">Dólares ($)</option>
                  </select>
                </label>

                <label className="config-field-v2">
                  <span>Impuesto (%)</span>
                  <input
                    type="number"
                    min="0"
                    step="0.01"
                    value={config.impuesto}
                    onChange={(e) =>
                      actualizarCampo("impuesto", Number(e.target.value))
                    }
                  />
                </label>

                <label className="config-field-v2">
                  <span>Pago QR</span>
                  <select
                    value={Number(config.qr_activo ?? 1)}
                    onChange={(e) =>
                      actualizarCampo("qr_activo", Number(e.target.value))
                    }
                  >
                    <option value={1}>Activado</option>
                    <option value={0}>Desactivado</option>
                  </select>
                </label>
              </div>
            </section>

            <section className="config-card-v2">
              <div className="config-card-title-v2">
                <h2>Apariencia</h2>
                <p>Colores visibles en el menú y botones.</p>
              </div>

              <div className="config-grid-v2 config-grid-three-v2">
                <label className="config-field-v2">
                  <span>Color principal</span>
                  <div className="config-color-box-v2">
                    <input
                      type="color"
                      value={config.color_principal}
                      onChange={(e) =>
                        actualizarCampo("color_principal", e.target.value)
                      }
                    />
                    <strong>{config.color_principal}</strong>
                  </div>
                </label>

                <label className="config-field-v2">
                  <span>Fondo del menú</span>
                  <div className="config-color-box-v2">
                    <input
                      type="color"
                      value={config.color_secundario}
                      onChange={(e) =>
                        actualizarCampo("color_secundario", e.target.value)
                      }
                    />
                    <strong>{config.color_secundario}</strong>
                  </div>
                </label>

                <label className="config-field-v2">
                  <span>Botones del menú</span>
                  <div className="config-color-box-v2">
                    <input
                      type="color"
                      value={config.color_menu_item}
                      onChange={(e) =>
                        actualizarCampo("color_menu_item", e.target.value)
                      }
                    />
                    <strong>{config.color_menu_item}</strong>
                  </div>
                </label>

                <label className="config-field-v2">
                  <span>Color de letra</span>
                  <div className="config-color-box-v2">
                    <input
                      type="color"
                      value={config.color_texto}
                      onChange={(e) =>
                        actualizarCampo("color_texto", e.target.value)
                      }
                    />
                    <strong>{config.color_texto}</strong>
                  </div>
                </label>

                <label className="config-field-v2">
                  <span>Modo visual</span>
                  <select
                    value={config.modo_tema}
                    onChange={(e) =>
                      actualizarCampo("modo_tema", e.target.value)
                    }
                  >
                    <option value="claro">Claro</option>
                    <option value="oscuro">Oscuro</option>
                  </select>
                </label>
              </div>

              <div className="config-color-preview-v2">
                <div
                  style={{
                    background: config.color_principal,
                    color: config.color_texto,
                  }}
                >
                  Principal
                </div>

                <div
                  style={{
                    background: config.color_secundario,
                    color: config.color_texto,
                  }}
                >
                  Menú
                </div>

                <div
                  style={{
                    background: config.color_menu_item,
                    color: config.color_texto,
                  }}
                >
                  Botón menú
                </div>
              </div>
            </section>

            <section className="config-card-v2">
              <div className="config-card-title-v2">
                <h2>Logo</h2>
                <p>Agrega el logo del negocio.</p>
              </div>

              <input
                ref={inputLogoRef}
                className="logo-input-hidden"
                type="file"
                accept="image/png,image/jpeg,image/jpg,image/webp"
                onChange={seleccionarLogo}
              />

              <div className="logo-simple-layout">
                <div className="logo-simple-preview">
                  {logoSrc ? (
                    <img src={logoSrc} alt="Logo del negocio" />
                  ) : (
                    <span>{iniciales}</span>
                  )}
                </div>

                <div className="logo-simple-info">
                  <h3>Vista previa del logo</h3>
                  <p>Recomendado: imagen cuadrada. Máximo: 2 MB.</p>

                  <div className="logo-simple-data">
                    <div>
                      <span>Archivo</span>
                      <strong>{logoNombre || "Sin logo"}</strong>
                    </div>

                    <div>
                      <span>Tamaño</span>
                      <strong>{logoTamano || "No seleccionado"}</strong>
                    </div>
                  </div>

                  <div className="logo-simple-actions">
                    <button
                      type="button"
                      className="logo-btn-upload"
                      onClick={abrirSelectorLogo}
                    >
                      Subir logo
                    </button>

                    <button
                      type="button"
                      className="logo-btn-remove"
                      onClick={quitarLogo}
                      disabled={!config.logo}
                    >
                      Quitar
                    </button>
                  </div>
                </div>
              </div>
            </section>

            <section className="config-actions-v2">
              <button
                type="button"
                className="config-btn-primary config-btn-full-v2"
                onClick={guardarConfiguracion}
                disabled={guardando}
              >
                {guardando
                  ? "Guardando configuración..."
                  : "Guardar configuración"}
              </button>

              {mensaje && <p className="config-message-v2">{mensaje}</p>}
            </section>
          </main>

          <aside className="config-right-v2">
            <section className="config-preview-v2">
              <div
                className="config-preview-bar-v2"
                style={{ background: config.color_secundario }}
              ></div>

              <div className="config-preview-content-v2">
                <div
                  className="config-preview-logo-v2"
                  style={{
                    background: `linear-gradient(135deg, ${config.color_principal}, #38bdf8)`,
                    color: config.color_texto,
                  }}
                >
                  {logoSrc ? (
                    <img src={logoSrc} alt="Logo del negocio" />
                  ) : (
                    <span>{iniciales}</span>
                  )}
                </div>

                <h3>{config.nombre_negocio || "Mi Negocio"}</h3>
                <p>{config.direccion || "Dirección del negocio"}</p>

                <div className="config-preview-list-v2">
                  <div>
                    <span>Teléfono</span>
                    <strong>{config.telefono || "Sin registrar"}</strong>
                  </div>

                  <div>
                    <span>Correo</span>
                    <strong>{config.correo || "Sin registrar"}</strong>
                  </div>

                  <div>
                    <span>Moneda</span>
                    <strong>{config.moneda}</strong>
                  </div>

                  <div>
                    <span>Pago QR</span>
                    <strong>
                      {Number(config.qr_activo ?? 1) === 1
                        ? "Activado"
                        : "Desactivado"}
                    </strong>
                  </div>
                </div>

                <div className="config-preview-ticket-v2">
                  <div>
                    <span>Vista previa</span>
                    <strong>Total: {config.moneda} 125.00</strong>
                  </div>

                  <button
                    type="button"
                    style={{
                      background: config.color_principal,
                      color: config.color_texto,
                    }}
                  >
                    Finalizar venta
                  </button>
                </div>
              </div>
            </section>
          </aside>
        </div>
      )}
    </section>
  );
}

export default Configuracion;
