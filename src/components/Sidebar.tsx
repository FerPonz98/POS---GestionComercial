import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import "./Sidebar.css";

export type Vista =
  | "dashboard"
  | "pos"
  | "productos"
  | "inventario"
  | "caja"
  | "reportes"
  | "configuracion";

type MenuItem = {
  nombre: string;
  codigo: string;
  vista: Vista;
};

type SidebarProps = {
  vistaActiva: Vista;
  cambiarVista: (vista: Vista) => void;
};

type ConfiguracionSidebar = {
  nombre_negocio: string;
  logo?: string | null;
};

const menuItems: MenuItem[] = [
  { nombre: "Dashboard", codigo: "DB", vista: "dashboard" },
  { nombre: "POS", codigo: "PV", vista: "pos" },
  { nombre: "Productos", codigo: "PR", vista: "productos" },
  { nombre: "Inventario", codigo: "IN", vista: "inventario" },
  { nombre: "Caja", codigo: "CJ", vista: "caja" },
  { nombre: "Reportes", codigo: "RP", vista: "reportes" },
  { nombre: "Configuración", codigo: "CF", vista: "configuracion" },
];

function Sidebar({ vistaActiva, cambiarVista }: SidebarProps) {
  const [nombreNegocio, setNombreNegocio] = useState("GestiónComercial");
  const [logo, setLogo] = useState<string | null>(null);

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

  useEffect(() => {
    cargarConfiguracionSidebar();

    window.addEventListener(
      "pos-configuracion-actualizada",
      cargarConfiguracionSidebar,
    );

    return () => {
      window.removeEventListener(
        "pos-configuracion-actualizada",
        cargarConfiguracionSidebar,
      );
    };
  }, []);

  const iniciales =
    nombreNegocio
      .split(" ")
      .filter(Boolean)
      .slice(0, 2)
      .map((palabra) => palabra[0])
      .join("")
      .toUpperCase() || "GC";

  return (
    <aside className="pos-sidebar">
      <div className="pos-sidebar-brand">
        <div className="pos-sidebar-logo">
          {logo ? (
            <img src={logo} alt="Logo del negocio" />
          ) : (
            <span>{iniciales}</span>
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
            onClick={() => cambiarVista(item.vista)}
            className={`pos-sidebar-item ${vistaActiva === item.vista ? "active" : ""}`}
          >
            <span>{item.codigo}</span>
            <strong>{item.nombre}</strong>
          </button>
        ))}
      </nav>

      <div className="pos-sidebar-footer">
        <p>Licencia</p>
        <strong>Activa</strong>
      </div>
    </aside>
  );
}

export default Sidebar;
