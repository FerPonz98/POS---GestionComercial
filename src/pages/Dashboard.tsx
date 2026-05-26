import "./Dashboard.css";

function Dashboard() {
  return (
    <section className="dashboard-page">
      <header className="dashboard-header">
        <div>
          <span className="dashboard-kicker">Panel principal</span>
          <h1>Dashboard</h1>
          <p>Resumen rápido del estado del negocio.</p>
        </div>

        <button type="button" className="dashboard-main-button">
          Nueva venta
        </button>
      </header>

      <section className="dashboard-stats">
        <article className="dashboard-card">
          <span className="dashboard-code">VT</span>
          <p>Ventas de hoy</p>
          <h2>Bs 0.00</h2>
          <small>Total vendido en el día</small>
        </article>

        <article className="dashboard-card">
          <span className="dashboard-code">PR</span>
          <p>Productos</p>
          <h2>0</h2>
          <small>Productos registrados</small>
        </article>

        <article className="dashboard-card">
          <span className="dashboard-code">CJ</span>
          <p>Caja</p>
          <h2>Cerrada</h2>
          <small>Estado actual de caja</small>
        </article>

        <article className="dashboard-card">
          <span className="dashboard-code">ST</span>
          <p>Stock bajo</p>
          <h2>0</h2>
          <small>Productos bajo mínimo</small>
        </article>
      </section>

      <section className="dashboard-actions">
        <div className="dashboard-section-title">
          <h2>Accesos rápidos</h2>
          <p>Operaciones principales del sistema.</p>
        </div>

        <div className="dashboard-action-grid">
          <button type="button">
            <span>PV</span>
            <strong>Iniciar venta</strong>
          </button>

          <button type="button">
            <span>PR</span>
            <strong>Registrar producto</strong>
          </button>

          <button type="button">
            <span>CJ</span>
            <strong>Abrir caja</strong>
          </button>

          <button type="button">
            <span>RP</span>
            <strong>Ver reportes</strong>
          </button>
        </div>
      </section>
    </section>
  );
}

export default Dashboard;
