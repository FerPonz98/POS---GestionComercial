import { useState } from "react";

import "./App.css";

import MainLayout from "./layouts/MainLayout";
import type { Vista } from "./components/Sidebar";

import Dashboard from "./pages/Dashboard";
import Configuracion from "./pages/Configuracion";
import Inventario from "./pages/Inventario";
import Usuarios from "./pages/Usuarios";
import Productos from "./pages/Productos";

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

  return (
    <MainLayout vistaActiva={vistaActiva} cambiarVista={setVistaActiva}>
      {renderizarVista()}
    </MainLayout>
  );
}

export default App;
