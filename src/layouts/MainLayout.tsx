import type { ReactNode } from "react";
import Sidebar, { type Vista } from "../components/Sidebar";
import "./MainLayout.css";

type MainLayoutProps = {
  children: ReactNode;
  vistaActiva: Vista;
  cambiarVista: (vista: Vista) => void;
};

function MainLayout({ children, vistaActiva, cambiarVista }: MainLayoutProps) {
  return (
    <div className="pos-main-layout">
      <Sidebar vistaActiva={vistaActiva} cambiarVista={cambiarVista} />

      <main className="pos-main-content">{children}</main>
    </div>
  );
}

export default MainLayout;
