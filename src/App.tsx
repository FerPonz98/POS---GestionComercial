import { useEffect, useState } from "react";

import "./App.css";

import MainLayout from "./layouts/MainLayout";
import type { Vista } from "./components/Sidebar";

import Dashboard from "./pages/Dashboard";
import Configuracion from "./pages/Configuracion";
import Inventario from "./pages/Inventario";
import Usuarios from "./pages/Usuarios";
import Productos from "./pages/Productos";
import Login, { type UsuarioSesion } from "./pages/Login";

const nombresVista: Record<Vista, string> = {
  dashboard: "Dashboard",
  pos: "POS",
  productos: "Productos",
  inventario: "Inventario",
  caja: "Caja",
  reportes: "Reportes",
  usuarios: "Usuarios",
  configuracion: "Configuración",
};

const descripcionVista: Record<Vista, string> = {
  dashboard: "Resumen general del negocio.",
  pos: "Pantalla para registrar ventas.",
  productos: "Catálogo de productos disponibles para la venta.",
  inventario: "Control de stock y existencias.",
  caja: "Apertura, cierre y movimientos de caja.",
  reportes: "Reportes de ventas, inventario y caja.",
  usuarios: "Administración de usuarios, roles y permisos.",
  configuracion: "Datos y apariencia del negocio.",
};

function ModuloPendiente({ vista }: { vista: Vista }) {
  return (
    <section className="empty-page">
      <div className="empty-card">
        <span>Módulo</span>
        <h2>{nombresVista[vista]}</h2>
        <p>{descripcionVista[vista]}</p>
        <small>Este módulo se construirá en el siguiente paso.</small>
      </div>
    </section>
  );
}

function App() {
  const [vistaActiva, setVistaActiva] = useState<Vista>("dashboard");
  const [usuarioActual, setUsuarioActual] = useState<UsuarioSesion | null>(
    null,
  );
  const [cargandoSesion, setCargandoSesion] = useState(true);

  useEffect(() => {
    const usuarioGuardado = localStorage.getItem("usuario_actual");

    if (usuarioGuardado) {
      try {
        const usuarioParseado = JSON.parse(usuarioGuardado) as UsuarioSesion;
        setUsuarioActual(usuarioParseado);
      } catch {
        localStorage.removeItem("usuario_actual");
        setUsuarioActual(null);
      }
    }

    setCargandoSesion(false);
  }, []);

  function cerrarSesion() {
    localStorage.removeItem("usuario_actual");
    setUsuarioActual(null);
    setVistaActiva("dashboard");
  }

  function renderizarVista() {
    switch (vistaActiva) {
      case "dashboard":
        return <Dashboard />;

      case "productos":
        return <Productos />;

      case "inventario":
        return <Inventario />;

      case "usuarios":
        return <Usuarios />;

      case "configuracion":
        return <Configuracion />;

      case "pos":
      case "caja":
      case "reportes":
        return <ModuloPendiente vista={vistaActiva} />;

      default:
        return <Dashboard />;
    }
  }

  if (cargandoSesion) {
    return (
      <div className="app-loading">
        <div className="app-loading-card">
          <strong>GestiónComercial</strong>
          <span>Cargando sesión...</span>
        </div>
      </div>
    );
  }

  if (!usuarioActual) {
    return <Login onLogin={setUsuarioActual} />;
  }

  return (
    <MainLayout
      vistaActiva={vistaActiva}
      cambiarVista={setVistaActiva}
      usuarioActual={usuarioActual}
      onLogout={cerrarSesion}
    >
      {renderizarVista()}
    </MainLayout>
  );
}

export default App;
