import "./App.css";

type MenuItem = {
  nombre: string;
  codigo: string;
};

const menuItems: MenuItem[] = [
  { nombre: "Dashboard", codigo: "DB" },
  { nombre: "POS", codigo: "PV" },
  { nombre: "Productos", codigo: "PR" },
  { nombre: "Inventario", codigo: "IN" },
  { nombre: "Caja", codigo: "CJ" },
  { nombre: "Reportes", codigo: "RP" },
  { nombre: "Configuración", codigo: "CF" },
];

function App() {
  return (
    <div className="app-layout">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-logo">GC</div>
          <div>
            <h1>GestiónComercial</h1>
            <p>Sistema de gestión comercial</p>
          </div>
        </div>

        <nav className="menu">
          {menuItems.map((item) => (
            <button key={item.nombre} className="menu-button">
              <span className="menu-code">{item.codigo}</span>
              <span>{item.nombre}</span>
            </button>
          ))}
        </nav>
      </aside>

      <main className="main-content">
        <header className="topbar">
          <div>
            <h2>Dashboard</h2>
            <p>Bienvenido al sistema de gestión comercial.</p>
          </div>

          <button className="primary-button">Nueva venta</button>
        </header>

        <section className="welcome-card">
          <div>
            <span className="welcome-label">Inicio</span>
            <h3>Base inicial del sistema de gestión comercial</h3>
            <p>
              Desde este panel podrás controlar ventas, productos, inventario,
              caja, reportes y configuración del negocio.
            </p>
          </div>
        </section>

        <section className="stats-grid">
          <article className="stat-card">
            <span className="stat-code">VT</span>
            <p>Ventas de hoy</p>
            <h3>Bs 0.00</h3>
          </article>

          <article className="stat-card">
            <span className="stat-code">PR</span>
            <p>Productos</p>
            <h3>0 registrados</h3>
          </article>

          <article className="stat-card">
            <span className="stat-code">CJ</span>
            <p>Caja</p>
            <h3>Cerrada</h3>
          </article>

          <article className="stat-card">
            <span className="stat-code">ST</span>
            <p>Stock bajo</p>
            <h3>0 productos</h3>
          </article>
        </section>

        <section className="quick-actions">
          <h3>Accesos rápidos</h3>

          <div className="actions-grid">
            <button>Iniciar venta</button>
            <button>Registrar producto</button>
            <button>Abrir caja</button>
            <button>Ver reportes</button>
          </div>
        </section>
      </main>
    </div>
  );
}

export default App;
