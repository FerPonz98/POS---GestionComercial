import { useEffect, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";

import "./Sidebar.css";
import type { UsuarioSesion } from "../pages/Login";

export type Vista =
  | "dashboard"
  | "pos"
  | "productos"
  | "inventario"
  | "caja"
  | "reportes"
  | "usuarios"
  | "configuracion";

type MenuItem = {
  nombre: string;
  vista: Vista;
  icono: ReactNode;
};

type SidebarProps = {
  vistaActiva: Vista;
  cambiarVista: (vista: Vista) => void;
  usuarioActual: UsuarioSesion;
  onLogout: () => void;
};

type ConfiguracionSidebar = {
  nombre_negocio: string;
  logo?: string | null;
};

<<<<<<< HEAD
type UsuarioActual = {
  id: number;
  nombre: string;
  usuario: string;
  rol_id?: number;
  rol: string;
};

=======
>>>>>>> feature/Inventario-Login
/* ===================================================== */
/* ICONOS LINEALES */
/* ===================================================== */

function IconDashboard() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <rect x="4" y="4" width="6" height="6" rx="1.5" />
      <rect x="14" y="4" width="6" height="6" rx="1.5" />
      <rect x="4" y="14" width="6" height="6" rx="1.5" />
      <rect x="14" y="14" width="6" height="6" rx="1.5" />
    </svg>
  );
}

function IconPOS() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <rect x="4" y="5" width="16" height="14" rx="2" />
      <path d="M8 9h8" />
      <path d="M8 13h3" />
      <path d="M15 13h1" />
      <path d="M8 17h8" />
    </svg>
  );
}

function IconProductos() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path d="M4 7l8-4 8 4-8 4-8-4Z" />
      <path d="M4 7v10l8 4 8-4V7" />
      <path d="M12 11v10" />
    </svg>
  );
}

function IconInventario() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path d="M5 7h14" />
      <path d="M6 7l1 13h10l1-13" />
      <path d="M9 7V5a3 3 0 0 1 6 0v2" />
      <path d="M9 12h6" />
      <path d="M9 16h6" />
    </svg>
  );
}

function IconCaja() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <rect x="3" y="8" width="18" height="11" rx="2" />
      <path d="M7 8V5h10v3" />
      <path d="M7 13h4" />
      <circle cx="17" cy="13" r="1" />
    </svg>
  );
}

function IconReportes() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path d="M4 19V5" />
      <path d="M4 19h16" />
      <path d="M8 16v-5" />
      <path d="M12 16V8" />
      <path d="M16 16v-3" />
    </svg>
  );
}

function IconUsuarios() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" />
      <circle cx="9" cy="7" r="4" />
      <path d="M22 21v-2a4 4 0 0 0-3-3.87" />
      <path d="M16 3.13a4 4 0 0 1 0 7.75" />
    </svg>
  );
}

function IconConfiguracion() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="12" cy="12" r="3" />
      <path d="M19.4 15a1.8 1.8 0 0 0 .36 1.98l.03.03a2 2 0 0 1-2.82 2.82l-.03-.03A1.8 1.8 0 0 0 15 19.4a1.8 1.8 0 0 0-1 .6 2 2 0 0 1-4 0 1.8 1.8 0 0 0-1-.6 1.8 1.8 0 0 0-1.98.36l-.03.03a2 2 0 0 1-2.82-2.82l.03-.03A1.8 1.8 0 0 0 4.6 15a1.8 1.8 0 0 0-.6-1 2 2 0 0 1 0-4 1.8 1.8 0 0 0 .6-1 1.8 1.8 0 0 0-.36-1.98l-.03-.03a2 2 0 0 1 2.82-2.82l.03.03A1.8 1.8 0 0 0 9 4.6a1.8 1.8 0 0 0 1-.6 2 2 0 0 1 4 0 1.8 1.8 0 0 0 1 .6 1.8 1.8 0 0 0 1.98-.36l.03-.03a2 2 0 0 1 2.82 2.82l-.03.03A1.8 1.8 0 0 0 19.4 9a1.8 1.8 0 0 0 .6 1 2 2 0 0 1 0 4 1.8 1.8 0 0 0-.6 1Z" />
    </svg>
  );
}

const menuItems: MenuItem[] = [
  { nombre: "Dashboard", vista: "dashboard", icono: <IconDashboard /> },
  { nombre: "POS", vista: "pos", icono: <IconPOS /> },
  { nombre: "Productos", vista: "productos", icono: <IconProductos /> },
  { nombre: "Inventario", vista: "inventario", icono: <IconInventario /> },
  { nombre: "Caja", vista: "caja", icono: <IconCaja /> },
  { nombre: "Reportes", vista: "reportes", icono: <IconReportes /> },
  { nombre: "Usuarios", vista: "usuarios", icono: <IconUsuarios /> },
  {
    nombre: "Configuración",
    vista: "configuracion",
    icono: <IconConfiguracion />,
  },
];

function Sidebar({
  vistaActiva,
  cambiarVista,
  usuarioActual,
  onLogout,
}: SidebarProps) {
  const [nombreNegocio, setNombreNegocio] = useState("GestiónComercial");
  const [logo, setLogo] = useState<string | null>(null);
<<<<<<< HEAD
  const [sidebarReducido, setSidebarReducido] = useState(true);
  const [usuarioActual, setUsuarioActual] = useState<UsuarioActual | null>(
    null,
  );
=======
  const [sidebarReducido, setSidebarReducido] = useState(false);

  const sidebarTimeoutRef = useRef<number | null>(null);

  function limpiarTimeoutSidebar() {
    if (sidebarTimeoutRef.current !== null) {
      window.clearTimeout(sidebarTimeoutRef.current);
      sidebarTimeoutRef.current = null;
    }
  }

  function expandirSidebarPorMouse() {
    limpiarTimeoutSidebar();
    setSidebarReducido(false);
  }

  function reducirSidebarPorMouse() {
    limpiarTimeoutSidebar();

    sidebarTimeoutRef.current = window.setTimeout(() => {
      setSidebarReducido(true);
    }, 250);
  }
>>>>>>> feature/Inventario-Login

  const sidebarTimeoutRef = useRef<number | null>(null);

  function limpiarTimeoutSidebar() {
    if (sidebarTimeoutRef.current !== null) {
      window.clearTimeout(sidebarTimeoutRef.current);
      sidebarTimeoutRef.current = null;
    }
  }

  function expandirSidebarPorMouse() {
    limpiarTimeoutSidebar();
    setSidebarReducido(false);
  }

  function reducirSidebarPorMouse() {
    limpiarTimeoutSidebar();

    sidebarTimeoutRef.current = window.setTimeout(() => {
      setSidebarReducido(true);
    }, 250);
  }

  async function cargarConfiguracionSidebar() {
    try {
      const data = await invoke<ConfiguracionSidebar>(
        "obtener_configuracion_negocio",
      );

      setNombreNegocio(data.nombre_negocio || "GestiónComercial");
      setLogo(data.logo || null);
    } catch (error) {
      console.error("No se pudo cargar configuración del sidebar:", error);
    }
  }

<<<<<<< HEAD
  async function cargarUsuarioActual() {
    try {
      const data = await invoke<UsuarioActual>("obtener_usuario_actual");
      setUsuarioActual(data);
    } catch (error) {
      console.error("No se pudo cargar usuario actual:", error);

      setUsuarioActual({
        id: 1,
        nombre: "Administrador",
        usuario: "admin",
        rol_id: 1,
        rol: "Administrador",
      });
    }
  }

=======
>>>>>>> feature/Inventario-Login
  useEffect(() => {
    cargarConfiguracionSidebar();

    window.addEventListener(
      "pos-configuracion-actualizada",
      cargarConfiguracionSidebar,
    );

    return () => {
      limpiarTimeoutSidebar();

      window.removeEventListener(
        "pos-configuracion-actualizada",
        cargarConfiguracionSidebar,
      );
    };
  }, []);

  const inicialesNegocio =
    nombreNegocio
      .split(" ")
      .filter(Boolean)
      .slice(0, 2)
      .map((palabra) => palabra[0])
      .join("")
      .toUpperCase() || "GC";

  const nombreUsuario = usuarioActual?.nombre || "Administrador";
  const rolUsuario = usuarioActual?.rol_nombre || "Administrador";

  const inicialesUsuario =
    nombreUsuario
      .split(" ")
      .filter(Boolean)
      .slice(0, 2)
      .map((palabra) => palabra[0])
      .join("")
      .toUpperCase() || "US";

  function seleccionarVista(vista: Vista) {
    cambiarVista(vista);
  }

  return (
    <aside
      className={`pos-sidebar ${sidebarReducido ? "reducido" : ""}`}
      onMouseEnter={expandirSidebarPorMouse}
      onMouseLeave={reducirSidebarPorMouse}
    >
      <div className="pos-sidebar-brand">
        <div className="pos-sidebar-logo">
          {logo ? (
            <img src={logo} alt="Logo del negocio" />
          ) : (
            <span>{inicialesNegocio}</span>
          )}
        </div>

        <div className="pos-sidebar-brand-text">
          <h1>{nombreNegocio || "GestiónComercial"}</h1>
          <p>Gestión comercial</p>
        </div>
      </div>

      <nav className="pos-sidebar-menu">
        {menuItems.map((item) => (
          <button
            key={item.vista}
            type="button"
            onClick={() => seleccionarVista(item.vista)}
            className={`pos-sidebar-item ${
              vistaActiva === item.vista ? "active" : ""
            }`}
            title={item.nombre}
          >
            <span className="pos-sidebar-icon">{item.icono}</span>
            <strong>{item.nombre}</strong>
          </button>
        ))}
      </nav>

      <div className="pos-sidebar-footer">
        <div className="pos-sidebar-footer-top">
          <div className="pos-sidebar-footer-icon">
            <span>{inicialesUsuario}</span>
          </div>

          <div className="pos-sidebar-footer-text">
            <p>{rolUsuario}</p>
            <strong>{nombreUsuario}</strong>
          </div>
        </div>

        <button type="button" className="pos-sidebar-logout" onClick={onLogout}>
          Cerrar sesión
        </button>
      </div>
    </aside>
  );
}

export default Sidebar;