import type { ReactNode } from "react";
import Sidebar, { type Vista } from "../components/Sidebar";
import type { UsuarioSesion } from "../pages/Login";
import "./MainLayout.css";

type MainLayoutProps = {
  children: ReactNode;
  vistaActiva: Vista;
  cambiarVista: (vista: Vista) => void;
  usuarioActual: UsuarioSesion;
  onLogout: () => void;
};

function MainLayout({
  children,
  vistaActiva,
  cambiarVista,
  usuarioActual,
  onLogout,
}: MainLayoutProps) {
  return (
    <div className="pos-main-layout">
      <Sidebar
        vistaActiva={vistaActiva}
        cambiarVista={cambiarVista}
        usuarioActual={usuarioActual}
        onLogout={onLogout}
      />

      <main className="pos-main-content">{children}</main>
    </div>
  );
}

export default MainLayout;