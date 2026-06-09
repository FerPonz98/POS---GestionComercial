import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./Login.css";

export type PermisoSesion = {
  modulo: string;
  puede_ver: number;
  puede_crear: number;
  puede_editar: number;
  puede_eliminar: number;
};

export type UsuarioSesion = {
  id: number;
  nombre: string;
  usuario: string;
  rol_id: number;
  rol_nombre: string;
  permisos: PermisoSesion[];
};

type ConfiguracionLogin = {
  nombre_negocio: string;
  logo?: string | null;
  color_principal?: string | null;
  color_secundario?: string | null;
  color_texto?: string | null;
  color_menu_item?: string | null;
  modo_tema?: string | null;
  login_mensaje?: string | null;
  login_fondo_color?: string | null;
  login_tarjeta_color?: string | null;
  login_texto_color?: string | null;
};

type LoginProps = {
  onLogin: (usuario: UsuarioSesion) => void;
};

const loginDefaults = {
  nombre_negocio: "Mi Negocio",
  login_mensaje: "Sistema local y seguro para tu negocio",
  color_principal: "#0080ff",
  color_texto: "#ffffff",
  login_fondo_color: "#eef7ff",
  login_tarjeta_color: "#ffffff",
  login_texto_color: "#0f172a",
};

function Login({ onLogin }: LoginProps) {
  const [usuario, setUsuario] = useState("");
  const [password, setPassword] = useState("");
  const [mostrarPassword, setMostrarPassword] = useState(false);
  const [cargando, setCargando] = useState(false);
  const [error, setError] = useState("");

  const [nombreNegocio, setNombreNegocio] = useState(
    loginDefaults.nombre_negocio,
  );
  const [logoNegocio, setLogoNegocio] = useState<string | null>(null);
  const [loginMensaje, setLoginMensaje] = useState(
    loginDefaults.login_mensaje,
  );

  function aplicarVariablesLogin(data: ConfiguracionLogin) {
    const principal = data.color_principal || loginDefaults.color_principal;
    const texto = data.color_texto || loginDefaults.color_texto;
    const fondo = data.login_fondo_color || loginDefaults.login_fondo_color;
    const tarjeta =
      data.login_tarjeta_color || loginDefaults.login_tarjeta_color;
    const textoLogin = data.login_texto_color || loginDefaults.login_texto_color;

    document.documentElement.style.setProperty("--pos-color-principal", principal);
    document.documentElement.style.setProperty("--pos-color-texto", texto);
    document.documentElement.style.setProperty("--pos-login-fondo", fondo);
    document.documentElement.style.setProperty("--pos-login-tarjeta", tarjeta);
    document.documentElement.style.setProperty("--pos-login-texto", textoLogin);
    document.documentElement.setAttribute("data-pos-theme", data.modo_tema || "claro");
  }

  useEffect(() => {
    async function cargarConfiguracionLogin() {
      try {
        const data = await invoke<ConfiguracionLogin>(
          "obtener_configuracion_negocio",
        );

        setNombreNegocio(data.nombre_negocio || loginDefaults.nombre_negocio);
        setLogoNegocio(data.logo || null);
        setLoginMensaje(
          data.login_mensaje || loginDefaults.login_mensaje,
        );

        aplicarVariablesLogin(data);
      } catch (error) {
        console.error("No se pudo cargar configuración del login:", error);
      }
    }

    cargarConfiguracionLogin();

    window.addEventListener(
      "pos-configuracion-actualizada",
      cargarConfiguracionLogin,
    );

    return () => {
      window.removeEventListener(
        "pos-configuracion-actualizada",
        cargarConfiguracionLogin,
      );
    };
  }, []);

  async function iniciarSesion(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault();

    if (!usuario.trim() || !password.trim()) {
      setError("Ingresa tu usuario y contraseña.");
      return;
    }

    try {
      setCargando(true);
      setError("");

      const usuarioSesion = await invoke<UsuarioSesion>("login_usuario", {
        usuario: usuario.trim(),
        password,
      });

      localStorage.setItem("usuario_actual", JSON.stringify(usuarioSesion));
      onLogin(usuarioSesion);
    } catch (err) {
      setError(String(err));
    } finally {
      setCargando(false);
    }
  }

  return (
    <main className="login-soft-page">
      <div className="login-soft-orb login-soft-orb-top" />
      <div className="login-soft-orb login-soft-orb-bottom" />
      <div className="login-soft-pattern" />

      <section className="login-soft-wrapper">
        <div className="login-soft-card">
          <header className="login-soft-header">
            <div className="login-soft-logo-glow">
              <div className="login-soft-logo">
                {logoNegocio ? (
                  <img src={logoNegocio} alt={`Logo de ${nombreNegocio}`} />
                ) : (
                  <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M5 15l4-4 3 3 6-7" />
                    <path d="M15 7h3v3" />
                  </svg>
                )}
              </div>
            </div>

            <h1>{nombreNegocio}</h1>
            <p>Acceso al sistema</p>
          </header>

          <form className="login-soft-form" onSubmit={iniciarSesion}>
            <label>
              Usuario
              <div className="login-soft-input">
                <span className="login-soft-input-icon">
                  <svg viewBox="0 0 24 24" aria-hidden="true">
                    <circle cx="12" cy="8" r="4" />
                    <path d="M4 20c1.8-4 4.5-6 8-6s6.2 2 8 6" />
                  </svg>
                </span>

                <input
                  type="text"
                  value={usuario}
                  onChange={(e) => setUsuario(e.target.value)}
                  placeholder="Ingrese su usuario"
                  autoComplete="username"
                />
              </div>
            </label>

            <label>
              Contraseña
              <div className="login-soft-input">
                <span className="login-soft-input-icon">
                  <svg viewBox="0 0 24 24" aria-hidden="true">
                    <rect x="5" y="10" width="14" height="10" rx="2" />
                    <path d="M8 10V7a4 4 0 0 1 8 0v3" />
                  </svg>
                </span>

                <input
                  type={mostrarPassword ? "text" : "password"}
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder="Ingrese su contraseña"
                  autoComplete="current-password"
                />

                <button
                  type="button"
                  className="login-soft-eye"
                  onClick={() => setMostrarPassword((actual) => !actual)}
                  aria-label="Mostrar u ocultar contraseña"
                >
                  {mostrarPassword ? (
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                      <path d="M3 3l18 18" />
                      <path d="M10.6 10.6a2 2 0 0 0 2.8 2.8" />
                      <path d="M9.5 5.3A8.8 8.8 0 0 1 12 5c5 0 8.5 4.5 9.5 7-0.4 1-1.2 2.2-2.3 3.3" />
                      <path d="M6.5 6.7C4.5 8 3.3 10.2 2.5 12c1 2.5 4.5 7 9.5 7 1.4 0 2.7-.3 3.8-.9" />
                    </svg>
                  ) : (
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                      <path d="M2.5 12S6 5 12 5s9.5 7 9.5 7-3.5 7-9.5 7-9.5-7-9.5-7Z" />
                      <circle cx="12" cy="12" r="3" />
                    </svg>
                  )}
                </button>
              </div>
            </label>

            <label className="login-soft-check">
              <input
                type="checkbox"
                checked={mostrarPassword}
                onChange={(e) => setMostrarPassword(e.target.checked)}
              />

              <span className="login-soft-check-box">
                <svg viewBox="0 0 24 24" aria-hidden="true">
                  <path d="M20 6L9 17l-5-5" />
                </svg>
              </span>

              <span>Mostrar contraseña</span>
            </label>

            {error && <div className="login-soft-error">{error}</div>}

            <button
              type="submit"
              className="login-soft-submit"
              disabled={cargando}
            >
              {cargando ? "Verificando..." : "Ingresar"}
            </button>
          </form>
        </div>

        {loginMensaje && (
          <div className="login-soft-note">
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M12 3l8 4v5c0 5-3.4 8.5-8 9-4.6-.5-8-4-8-9V7l8-4Z" />
              <path d="M9 12l2 2 4-5" />
            </svg>
            <span>{loginMensaje}</span>
          </div>
        )}
      </section>
    </main>
  );
}

export default Login;