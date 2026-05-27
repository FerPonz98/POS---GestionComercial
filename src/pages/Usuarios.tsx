import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

import "./Usuarios.css";

type Usuario = {
  id: number;
  nombre: string;
  usuario: string;
  rol_id: number;
  rol: string;
  estado: string;
  ultimo_acceso: string | null;
  fecha_creacion: string;
  correo?: string | null;
  telefono?: string | null;
  documento?: string | null;
  cargo?: string | null;
  observaciones?: string | null;
  fecha_expiracion?: string | null;
};

type Rol = {
  id: number;
  nombre: string;
  descripcion: string;
};

type Permiso = {
  id: number | null;
  rol_id: number;
  modulo: string;
  puede_ver: number;
  puede_crear: number;
  puede_editar: number;
  puede_eliminar: number;
};

type UsuarioFormulario = {
  id: number | null;
  nombre: string;
  usuario: string;
  password: string;
  rol_id: number;
  estado: string;
  correo: string;
  telefono: string;
  documento: string;
  cargo: string;
  observaciones: string;
  fecha_expiracion: string;
};

type AccionPermiso =
  | "puede_ver"
  | "puede_crear"
  | "puede_editar"
  | "puede_eliminar";

type ConfigModulo = {
  nombre: string;
  descripcion: string;
  acciones: {
    campo: AccionPermiso;
    etiqueta: string;
  }[];
};

type ModalConfirmacion = {
  tipo: "activar" | "desactivar" | "eliminar";
  usuario: Usuario;
};

const usuarioInicial: UsuarioFormulario = {
  id: null,
  nombre: "",
  usuario: "",
  password: "",
  rol_id: 1,
  estado: "activo",
  correo: "",
  telefono: "",
  documento: "",
  cargo: "",
  observaciones: "",
  fecha_expiracion: "",
};

const ordenModulos = [
  "dashboard",
  "pos",
  "productos",
  "inventario",
  "caja",
  "reportes",
  "usuarios",
  "configuracion",
];

const configuracionModulos: Record<string, ConfigModulo> = {
  dashboard: {
    nombre: "Dashboard",
    descripcion: "Resumen general del negocio.",
    acciones: [{ campo: "puede_ver", etiqueta: "Ver dashboard" }],
  },
  pos: {
    nombre: "POS / Ventas",
    descripcion: "Registro y control de ventas.",
    acciones: [
      { campo: "puede_ver", etiqueta: "Ver POS" },
      { campo: "puede_crear", etiqueta: "Registrar venta" },
      { campo: "puede_editar", etiqueta: "Editar venta" },
      { campo: "puede_eliminar", etiqueta: "Anular venta" },
    ],
  },
  productos: {
    nombre: "Productos",
    descripcion: "Productos simples y compuestos.",
    acciones: [
      { campo: "puede_ver", etiqueta: "Ver productos" },
      { campo: "puede_crear", etiqueta: "Crear producto" },
      { campo: "puede_editar", etiqueta: "Editar producto" },
      { campo: "puede_eliminar", etiqueta: "Desactivar producto" },
    ],
  },
  inventario: {
    nombre: "Inventario",
    descripcion: "Stock, insumos y existencias.",
    acciones: [
      { campo: "puede_ver", etiqueta: "Ver inventario" },
      { campo: "puede_crear", etiqueta: "Registrar entrada" },
      { campo: "puede_editar", etiqueta: "Ajustar stock" },
      { campo: "puede_eliminar", etiqueta: "Desactivar ítem" },
    ],
  },
  caja: {
    nombre: "Caja",
    descripcion: "Apertura, movimientos y cierre.",
    acciones: [
      { campo: "puede_ver", etiqueta: "Ver caja" },
      { campo: "puede_crear", etiqueta: "Abrir caja" },
      { campo: "puede_editar", etiqueta: "Registrar movimiento" },
      { campo: "puede_eliminar", etiqueta: "Cerrar caja" },
    ],
  },
  reportes: {
    nombre: "Reportes",
    descripcion: "Reportes de ventas, caja e inventario.",
    acciones: [
      { campo: "puede_ver", etiqueta: "Ver reportes" },
      { campo: "puede_crear", etiqueta: "Exportar reportes" },
    ],
  },
  usuarios: {
    nombre: "Usuarios",
    descripcion: "Usuarios, roles y accesos.",
    acciones: [
      { campo: "puede_ver", etiqueta: "Ver usuarios" },
      { campo: "puede_crear", etiqueta: "Crear usuario" },
      { campo: "puede_editar", etiqueta: "Editar usuario" },
      { campo: "puede_eliminar", etiqueta: "Desactivar usuario" },
    ],
  },
  configuracion: {
    nombre: "Configuración",
    descripcion: "Datos, logo, colores y ajustes del negocio.",
    acciones: [
      { campo: "puede_ver", etiqueta: "Ver configuración" },
      { campo: "puede_editar", etiqueta: "Editar configuración" },
    ],
  },
};

function normalizarPermisos(permisos: Permiso[]) {
  const mapa = new Map<string, Permiso>();

  permisos.forEach((permiso) => {
    const existente = mapa.get(permiso.modulo);

    if (!existente) {
      mapa.set(permiso.modulo, permiso);
      return;
    }

    mapa.set(permiso.modulo, {
      id: existente.id ?? permiso.id,
      rol_id: permiso.rol_id,
      modulo: permiso.modulo,
      puede_ver: Math.max(existente.puede_ver, permiso.puede_ver),
      puede_crear: Math.max(existente.puede_crear, permiso.puede_crear),
      puede_editar: Math.max(existente.puede_editar, permiso.puede_editar),
      puede_eliminar: Math.max(
        existente.puede_eliminar,
        permiso.puede_eliminar,
      ),
    });
  });

  return Array.from(mapa.values()).sort((a, b) => {
    const ordenA = ordenModulos.indexOf(a.modulo);
    const ordenB = ordenModulos.indexOf(b.modulo);

    return (ordenA === -1 ? 99 : ordenA) - (ordenB === -1 ? 99 : ordenB);
  });
}

function valorVacio(valor?: string | null, reemplazo = "No registrado") {
  if (!valor || !valor.trim()) return reemplazo;
  return valor;
}

function iniciales(nombre: string) {
  return (
    nombre
      .split(" ")
      .filter(Boolean)
      .slice(0, 2)
      .map((parte) => parte[0])
      .join("")
      .toUpperCase() || "US"
  );
}

function Usuarios() {
  const [usuarios, setUsuarios] = useState<Usuario[]>([]);
  const [roles, setRoles] = useState<Rol[]>([]);
  const [permisos, setPermisos] = useState<Permiso[]>([]);
  const [formulario, setFormulario] =
    useState<UsuarioFormulario>(usuarioInicial);

  const [pestanaActiva, setPestanaActiva] = useState<"usuarios" | "accesos">(
    "usuarios",
  );
  const [busqueda, setBusqueda] = useState("");
  const [rolPermisosId, setRolPermisosId] = useState<number>(1);

  const [modalAbierto, setModalAbierto] = useState(false);
  const [modalConfirmacion, setModalConfirmacion] =
    useState<ModalConfirmacion | null>(null);
  const [usuarioDetalle, setUsuarioDetalle] = useState<Usuario | null>(null);
  const [cargando, setCargando] = useState(true);
  const [guardando, setGuardando] = useState(false);
  const [cargandoPermisos, setCargandoPermisos] = useState(false);
  const [guardandoPermisos, setGuardandoPermisos] = useState(false);
  const [procesandoConfirmacion, setProcesandoConfirmacion] = useState(false);
  const [mensaje, setMensaje] = useState("");

  async function cargarUsuariosYRoles() {
    try {
      setCargando(true);
      setMensaje("");

      const [usuariosData, rolesData] = await Promise.all([
        invoke<Usuario[]>("listar_usuarios"),
        invoke<Rol[]>("listar_roles"),
      ]);

      setUsuarios(usuariosData || []);
      setRoles(rolesData || []);

      if (rolesData?.length && !rolPermisosId) {
        setRolPermisosId(rolesData[0].id);
      }
    } catch (error) {
      console.error("Error cargando usuarios:", error);
      setMensaje(`No se pudo cargar usuarios: ${String(error)}`);
    } finally {
      setCargando(false);
    }
  }

  async function cargarPermisos(rolId: number) {
    try {
      setCargandoPermisos(true);
      setMensaje("");

      const data = await invoke<Permiso[]>("listar_permisos_rol", {
        rolId,
      });

      setPermisos(normalizarPermisos(data || []));
    } catch (error) {
      console.error("Error cargando accesos:", error);
      setMensaje(`No se pudo cargar accesos: ${String(error)}`);
    } finally {
      setCargandoPermisos(false);
    }
  }

  useEffect(() => {
    cargarUsuariosYRoles();
  }, []);

  useEffect(() => {
    if (pestanaActiva === "accesos" && rolPermisosId) {
      cargarPermisos(rolPermisosId);
    }
  }, [pestanaActiva, rolPermisosId]);

  function abrirNuevoUsuario() {
    setFormulario({
      ...usuarioInicial,
      rol_id: roles[0]?.id || 1,
    });

    setMensaje("");
    setModalAbierto(true);
  }

  function editarUsuario(usuario: Usuario) {
    setFormulario({
      id: usuario.id,
      nombre: usuario.nombre || "",
      usuario: usuario.usuario || "",
      password: "",
      rol_id: usuario.rol_id,
      estado: usuario.estado || "activo",
      correo: usuario.correo || "",
      telefono: usuario.telefono || "",
      documento: usuario.documento || "",
      cargo: usuario.cargo || "",
      observaciones: usuario.observaciones || "",
      fecha_expiracion: usuario.fecha_expiracion || "",
    });

    setMensaje("");
    setModalAbierto(true);
  }

  function cerrarModal() {
    if (guardando) return;
    setFormulario(usuarioInicial);
    setModalAbierto(false);
  }

  function actualizarCampo<K extends keyof UsuarioFormulario>(
    campo: K,
    valor: UsuarioFormulario[K],
  ) {
    setFormulario((actual) => ({
      ...actual,
      [campo]: valor,
    }));
  }

  async function guardarUsuario() {
    try {
      setGuardando(true);
      setMensaje("");

      const payload = {
        id: formulario.id,
        nombre: formulario.nombre.trim(),
        usuario: formulario.usuario.trim(),
        password: formulario.password.trim() || null,
        rol_id: Number(formulario.rol_id),
        estado: formulario.estado,
        correo: formulario.correo.trim() || null,
        telefono: formulario.telefono.trim() || null,
        documento: formulario.documento.trim() || null,
        cargo: formulario.cargo.trim() || null,
        observaciones: formulario.observaciones.trim() || null,
        fecha_expiracion: formulario.fecha_expiracion || null,
      };

      const respuesta = await invoke<string>("guardar_usuario", {
        usuario: payload,
      });

      setMensaje(respuesta || "Usuario guardado correctamente.");
      cerrarModal();
      await cargarUsuariosYRoles();
    } catch (error) {
      console.error("Error guardando usuario:", error);
      setMensaje(`No se pudo guardar: ${String(error)}`);
    } finally {
      setGuardando(false);
    }
  }

  function abrirModalDesactivar(usuario: Usuario) {
    if (usuario.id === 1) {
      setMensaje("No se puede desactivar el administrador principal.");
      return;
    }

    setMensaje("");
    setModalConfirmacion({
      tipo: "desactivar",
      usuario,
    });
  }

  function abrirModalEliminar(usuario: Usuario) {
    if (usuario.id === 1) {
      setMensaje("No se puede eliminar el administrador principal.");
      return;
    }

    setMensaje("");
    setModalConfirmacion({
      tipo: "eliminar",
      usuario,
    });
  }
  function abrirModalVerDatos(usuario: Usuario) {
    setUsuarioDetalle(usuario);
  }

  function cerrarModalVerDatos() {
    setUsuarioDetalle(null);
  }

  function abrirModalEstado(usuario: Usuario) {
    if (usuario.id === 1) {
      setMensaje("No se puede cambiar el estado del administrador principal.");
      return;
    }

    setMensaje("");

    setModalConfirmacion({
      tipo: usuario.estado === "activo" ? "desactivar" : "activar",
      usuario,
    });
  }
  function cerrarModalConfirmacion() {
    if (procesandoConfirmacion) return;
    setModalConfirmacion(null);
  }

  async function confirmarAccionUsuario() {
    if (!modalConfirmacion) return;

    const accionActual = modalConfirmacion;

    try {
      setProcesandoConfirmacion(true);
      setMensaje("");

      if (
        accionActual.tipo === "activar" ||
        accionActual.tipo === "desactivar"
      ) {
        const nuevoEstado =
          accionActual.tipo === "activar" ? "activo" : "inactivo";

        const respuesta = await invoke<string>("guardar_usuario", {
          usuario: {
            id: accionActual.usuario.id,
            nombre: accionActual.usuario.nombre,
            usuario: accionActual.usuario.usuario,
            password: null,
            rol_id: accionActual.usuario.rol_id,
            estado: nuevoEstado,
            correo: accionActual.usuario.correo || null,
            telefono: accionActual.usuario.telefono || null,
            documento: accionActual.usuario.documento || null,
            cargo: accionActual.usuario.cargo || null,
            observaciones: accionActual.usuario.observaciones || null,
            fecha_expiracion: accionActual.usuario.fecha_expiracion || null,
          },
        });

        setMensaje(
          respuesta ||
            (nuevoEstado === "activo"
              ? "Usuario activado correctamente."
              : "Usuario desactivado correctamente."),
        );
      }

      if (accionActual.tipo === "eliminar") {
        const respuesta = await invoke<string>("eliminar_usuario", {
          id: accionActual.usuario.id,
        });

        setMensaje(respuesta || "Usuario eliminado correctamente.");
      }

      setModalConfirmacion(null);
      await cargarUsuariosYRoles();
    } catch (error) {
      console.error("Error procesando usuario:", error);
      setModalConfirmacion(null);

      if (
        accionActual.tipo === "eliminar" &&
        String(error).includes("Command eliminar_usuario not found")
      ) {
        setMensaje(
          "No se pudo eliminar: falta registrar el comando eliminar_usuario en Rust.",
        );
      } else {
        setMensaje(`No se pudo completar la acción: ${String(error)}`);
      }
    } finally {
      setProcesandoConfirmacion(false);
    }
  }

  function cambiarPermiso(
    modulo: string,
    campo: AccionPermiso,
    valor: boolean,
  ) {
    setPermisos((actual) =>
      actual.map((permiso) =>
        permiso.modulo === modulo
          ? {
              ...permiso,
              [campo]: valor ? 1 : 0,
            }
          : permiso,
      ),
    );
  }

  async function guardarPermisos() {
    try {
      setGuardandoPermisos(true);
      setMensaje("");

      const permisosLimpios = normalizarPermisos(permisos);

      const respuesta = await invoke<string>("guardar_permisos_rol", {
        permisos: permisosLimpios,
      });

      setMensaje(respuesta || "Accesos actualizados correctamente.");
      await cargarPermisos(rolPermisosId);
    } catch (error) {
      console.error("Error guardando accesos:", error);
      setMensaje(`No se pudo guardar accesos: ${String(error)}`);
    } finally {
      setGuardandoPermisos(false);
    }
  }

  const usuariosFiltrados = useMemo(() => {
    const texto = busqueda.trim().toLowerCase();

    if (!texto) return usuarios;

    return usuarios.filter((usuario) => {
      return (
        usuario.nombre.toLowerCase().includes(texto) ||
        usuario.usuario.toLowerCase().includes(texto) ||
        usuario.rol.toLowerCase().includes(texto) ||
        usuario.estado.toLowerCase().includes(texto) ||
        String(usuario.correo || "")
          .toLowerCase()
          .includes(texto) ||
        String(usuario.telefono || "")
          .toLowerCase()
          .includes(texto) ||
        String(usuario.documento || "")
          .toLowerCase()
          .includes(texto) ||
        String(usuario.cargo || "")
          .toLowerCase()
          .includes(texto)
      );
    });
  }, [usuarios, busqueda]);

  const resumen = useMemo(() => {
    return {
      total: usuarios.length,
      activos: usuarios.filter((usuario) => usuario.estado === "activo").length,
      inactivos: usuarios.filter((usuario) => usuario.estado !== "activo")
        .length,
      administradores: usuarios.filter(
        (usuario) => usuario.rol === "Administrador",
      ).length,
    };
  }, [usuarios]);

  const rolSeleccionado = roles.find((rol) => rol.id === rolPermisosId);

  const tituloModalConfirmacion =
    modalConfirmacion?.tipo === "eliminar"
      ? "¿Eliminar definitivamente este usuario?"
      : modalConfirmacion?.tipo === "activar"
        ? "¿Activar este usuario?"
        : "¿Desactivar este usuario?";

  const textoBotonConfirmacion =
    modalConfirmacion?.tipo === "eliminar"
      ? procesandoConfirmacion
        ? "Eliminando..."
        : "Eliminar usuario"
      : modalConfirmacion?.tipo === "activar"
        ? procesandoConfirmacion
          ? "Activando..."
          : "Activar usuario"
        : procesandoConfirmacion
          ? "Desactivando..."
          : "Desactivar usuario";

  return (
    <section className="usuarios-page">
      <header className="usuarios-header">
        <div>
          <span className="usuarios-kicker">Usuarios</span>
          <h1>Usuarios, roles y accesos</h1>
          <p>
            Administra las personas que pueden entrar al sistema y define los
            accesos permitidos por rol.
          </p>
        </div>

        {pestanaActiva === "usuarios" && (
          <button
            type="button"
            className="usuarios-btn-primary"
            onClick={abrirNuevoUsuario}
          >
            Nuevo usuario
          </button>
        )}
      </header>

      <section className="usuarios-resumen">
        <article className="usuarios-card">
          <span>Total</span>
          <strong>{resumen.total}</strong>
          <p>Usuarios registrados</p>
        </article>

        <article className="usuarios-card">
          <span>Activos</span>
          <strong>{resumen.activos}</strong>
          <p>Con acceso permitido</p>
        </article>

        <article className="usuarios-card">
          <span>Inactivos</span>
          <strong>{resumen.inactivos}</strong>
          <p>Acceso bloqueado</p>
        </article>

        <article className="usuarios-card">
          <span>Administradores</span>
          <strong>{resumen.administradores}</strong>
          <p>Acceso completo</p>
        </article>
      </section>

      <div className="usuarios-tabs">
        <button
          type="button"
          className={pestanaActiva === "usuarios" ? "activo" : ""}
          onClick={() => setPestanaActiva("usuarios")}
        >
          Usuarios
        </button>

        <button
          type="button"
          className={pestanaActiva === "accesos" ? "activo" : ""}
          onClick={() => setPestanaActiva("accesos")}
        >
          Accesos por rol
        </button>
      </div>

      {mensaje && <p className="usuarios-mensaje">{mensaje}</p>}

      {pestanaActiva === "usuarios" ? (
        <section className="usuarios-panel">
          <div className="usuarios-panel-header">
            <div>
              <h2>Usuarios registrados</h2>
              <p>Listado de personas con acceso local al sistema.</p>
            </div>

            <div className="usuarios-filtros">
              <input
                value={busqueda}
                placeholder="Buscar por nombre, usuario, rol, correo..."
                onChange={(e) => setBusqueda(e.target.value)}
              />

              <button
                type="button"
                onClick={cargarUsuariosYRoles}
                disabled={cargando}
              >
                {cargando ? "Cargando..." : "Actualizar"}
              </button>
            </div>
          </div>

          {cargando ? (
            <div className="usuarios-empty">
              <div>
                <h3>Cargando usuarios...</h3>
                <p>Espera un momento.</p>
              </div>
            </div>
          ) : usuariosFiltrados.length === 0 ? (
            <div className="usuarios-empty">
              <div>
                <h3>No hay usuarios registrados</h3>
                <p>Crea usuarios para controlar el acceso al sistema.</p>
              </div>
            </div>
          ) : (
            <div className="usuarios-grid-cards">
              {usuariosFiltrados.map((usuario) => (
                <article
                  className={`usuario-card ${
                    usuario.estado === "activo" ? "activo" : "inactivo"
                  }`}
                  key={usuario.id}
                >
                  <div className="usuario-card-header">
                    <div className="usuario-avatar">
                      {iniciales(usuario.nombre)}
                    </div>

                    <div className="usuario-card-info">
                      <h3>{usuario.nombre}</h3>
                      <p>@{usuario.usuario}</p>

                      <div className="usuario-card-badges">
                        <span
                          className={`usuario-status ${
                            usuario.estado === "activo" ? "activo" : "inactivo"
                          }`}
                        >
                          {usuario.estado === "activo" ? "Activo" : "Inactivo"}
                        </span>

                        <span className="usuario-rol-badge">{usuario.rol}</span>
                      </div>
                    </div>
                  </div>

                  <div className="usuario-card-body">
                    <div className="usuario-data-row">
                      <span>Correo</span>
                      <strong>{valorVacio(usuario.correo)}</strong>
                    </div>

                    <div className="usuario-data-row">
                      <span>Teléfono</span>
                      <strong>{valorVacio(usuario.telefono)}</strong>
                    </div>

                    <div className="usuario-data-row">
                      <span>Documento / CI</span>
                      <strong>{valorVacio(usuario.documento)}</strong>
                    </div>

                    <div className="usuario-data-row">
                      <span>Cargo</span>
                      <strong>{valorVacio(usuario.cargo)}</strong>
                    </div>

                    <div className="usuario-data-row">
                      <span>Expira</span>
                      <strong>
                        {valorVacio(usuario.fecha_expiracion, "Sin fecha")}
                      </strong>
                    </div>

                    <div className="usuario-data-row">
                      <span>Último acceso</span>
                      <strong>
                        {valorVacio(usuario.ultimo_acceso, "Sin acceso")}
                      </strong>
                    </div>
                  </div>

                  {usuario.observaciones && (
                    <div className="usuario-data-row full">
                      <span>Observaciones</span>
                      <strong>{usuario.observaciones}</strong>
                    </div>
                  )}

                  <div className="usuario-card-actions">
                    <button
                      type="button"
                      onClick={() => abrirModalVerDatos(usuario)}
                    >
                      Ver datos
                    </button>

                    <button
                      type="button"
                      onClick={() => editarUsuario(usuario)}
                    >
                      Editar
                    </button>

                    <button
                      type="button"
                      className={
                        usuario.estado === "activo" ? "desactivar" : "activar"
                      }
                      disabled={usuario.id === 1}
                      onClick={() => abrirModalEstado(usuario)}
                    >
                      {usuario.estado === "activo" ? "Desactivar" : "Activar"}
                    </button>

                    <button
                      type="button"
                      className="eliminar"
                      disabled={usuario.id === 1}
                      onClick={() => abrirModalEliminar(usuario)}
                    >
                      Eliminar
                    </button>
                  </div>
                </article>
              ))}
            </div>
          )}
        </section>
      ) : (
        <section className="usuarios-panel">
          <div className="usuarios-panel-header">
            <div>
              <h2>Accesos por rol</h2>
              <p>
                Selecciona las acciones que puede realizar cada rol dentro de
                cada módulo.
              </p>
            </div>

            <div className="usuarios-filtros usuarios-filtros-small">
              <select
                value={rolPermisosId}
                onChange={(e) => setRolPermisosId(Number(e.target.value))}
              >
                {roles.map((rol) => (
                  <option key={rol.id} value={rol.id}>
                    {rol.nombre}
                  </option>
                ))}
              </select>

              <button
                type="button"
                onClick={guardarPermisos}
                disabled={guardandoPermisos || cargandoPermisos}
              >
                {guardandoPermisos ? "Guardando..." : "Guardar accesos"}
              </button>
            </div>
          </div>

          <div className="usuarios-rol-info">
            <strong>{rolSeleccionado?.nombre || "Rol seleccionado"}</strong>
            <span>{rolSeleccionado?.descripcion || "Sin descripción"}</span>
          </div>

          {cargandoPermisos ? (
            <div className="usuarios-empty">
              <div>
                <h3>Cargando accesos...</h3>
                <p>Espera un momento.</p>
              </div>
            </div>
          ) : permisos.length === 0 ? (
            <div className="usuarios-empty">
              <div>
                <h3>No hay accesos configurados</h3>
                <p>Verifica que los permisos iniciales estén creados.</p>
              </div>
            </div>
          ) : (
            <div className="usuarios-accesos-list">
              {permisos.map((permiso) => {
                const configModulo = configuracionModulos[permiso.modulo] || {
                  nombre: permiso.modulo,
                  descripcion: "Módulo del sistema.",
                  acciones: [
                    { campo: "puede_ver", etiqueta: "Ver" },
                    { campo: "puede_crear", etiqueta: "Crear" },
                    { campo: "puede_editar", etiqueta: "Editar" },
                    { campo: "puede_eliminar", etiqueta: "Eliminar" },
                  ],
                };

                return (
                  <article
                    className="usuarios-acceso-card"
                    key={`${permiso.rol_id}-${permiso.modulo}`}
                  >
                    <div className="usuarios-acceso-info">
                      <h3>{configModulo.nombre}</h3>
                      <p>{configModulo.descripcion}</p>
                    </div>

                    <div className="usuarios-acceso-opciones">
                      {configModulo.acciones.map((accion) => (
                        <label
                          key={`${permiso.modulo}-${accion.campo}`}
                          className="usuarios-acceso-check"
                        >
                          <input
                            type="checkbox"
                            checked={permiso[accion.campo] === 1}
                            onChange={(e) =>
                              cambiarPermiso(
                                permiso.modulo,
                                accion.campo,
                                e.target.checked,
                              )
                            }
                          />

                          <span>{accion.etiqueta}</span>
                        </label>
                      ))}
                    </div>
                  </article>
                );
              })}
            </div>
          )}
        </section>
      )}

      {modalAbierto && (
        <div className="usuarios-modal-overlay">
          <section className="usuarios-modal">
            <div className="usuarios-modal-header">
              <div>
                <span className="usuarios-kicker">
                  {formulario.id ? "Editar usuario" : "Nuevo usuario"}
                </span>

                <h2>{formulario.id ? "Editar usuario" : "Crear usuario"}</h2>

                <p>
                  Define los datos de acceso, rol y estado del usuario dentro
                  del sistema.
                </p>
              </div>

              <button
                type="button"
                className="usuarios-modal-close"
                onClick={cerrarModal}
                aria-label="Cerrar ventana"
                title="Cerrar"
              >
                ×
              </button>
            </div>

            <div className="usuarios-form-section">
              <h3 className="usuarios-form-section-title">Datos principales</h3>

              <div className="usuarios-grid">
                <label className="usuarios-field usuarios-field-full">
                  <span>Nombre completo</span>
                  <input
                    value={formulario.nombre}
                    placeholder="Ej. Juan Pérez"
                    onChange={(e) => actualizarCampo("nombre", e.target.value)}
                  />
                </label>

                <label className="usuarios-field">
                  <span>Usuario de acceso</span>
                  <input
                    value={formulario.usuario}
                    placeholder="Ej. juan"
                    onChange={(e) => actualizarCampo("usuario", e.target.value)}
                  />
                </label>

                <label className="usuarios-field">
                  <span>
                    {formulario.id ? "Nueva contraseña opcional" : "Contraseña"}
                  </span>
                  <input
                    type="password"
                    value={formulario.password}
                    placeholder={
                      formulario.id
                        ? "Dejar vacío para mantener"
                        : "Contraseña de acceso"
                    }
                    onChange={(e) =>
                      actualizarCampo("password", e.target.value)
                    }
                  />
                </label>

                <label className="usuarios-field">
                  <span>Rol</span>
                  <select
                    value={formulario.rol_id}
                    onChange={(e) =>
                      actualizarCampo("rol_id", Number(e.target.value))
                    }
                  >
                    {roles.map((rol) => (
                      <option key={rol.id} value={rol.id}>
                        {rol.nombre}
                      </option>
                    ))}
                  </select>
                </label>

                <label className="usuarios-field">
                  <span>Estado</span>
                  <select
                    value={formulario.estado}
                    onChange={(e) => actualizarCampo("estado", e.target.value)}
                  >
                    <option value="activo">Activo</option>
                    <option value="inactivo">Inactivo</option>
                  </select>
                </label>
              </div>
            </div>

            <div className="usuarios-form-section">
              <h3 className="usuarios-form-section-title">Datos opcionales</h3>

              <div className="usuarios-grid">
                <label className="usuarios-field">
                  <span>Correo</span>
                  <input
                    type="email"
                    value={formulario.correo}
                    placeholder="correo@ejemplo.com"
                    onChange={(e) => actualizarCampo("correo", e.target.value)}
                  />
                </label>

                <label className="usuarios-field">
                  <span>Teléfono</span>
                  <input
                    value={formulario.telefono}
                    placeholder="Ej. 70700000"
                    onChange={(e) =>
                      actualizarCampo("telefono", e.target.value)
                    }
                  />
                </label>

                <label className="usuarios-field">
                  <span>Documento / CI</span>
                  <input
                    value={formulario.documento}
                    placeholder="Ej. 12345678"
                    onChange={(e) =>
                      actualizarCampo("documento", e.target.value)
                    }
                  />
                </label>

                <label className="usuarios-field">
                  <span>Cargo interno</span>
                  <input
                    value={formulario.cargo}
                    placeholder="Ej. Cajero turno tarde"
                    onChange={(e) => actualizarCampo("cargo", e.target.value)}
                  />
                </label>

                <label className="usuarios-field">
                  <span>Fecha de expiración</span>
                  <input
                    type="date"
                    value={formulario.fecha_expiracion}
                    onChange={(e) =>
                      actualizarCampo("fecha_expiracion", e.target.value)
                    }
                  />
                  <small>Si lo dejas vacío, el usuario no vence.</small>
                </label>

                <label className="usuarios-field usuarios-field-full">
                  <span>Observaciones</span>
                  <textarea
                    value={formulario.observaciones}
                    placeholder="Notas internas sobre este usuario..."
                    onChange={(e) =>
                      actualizarCampo("observaciones", e.target.value)
                    }
                  />
                </label>
              </div>
            </div>

            <div className="usuarios-form-actions">
              <button
                type="button"
                className="usuarios-btn-light"
                onClick={cerrarModal}
              >
                Cancelar
              </button>

              <button
                type="button"
                className="usuarios-btn-primary"
                onClick={guardarUsuario}
                disabled={guardando}
              >
                {guardando
                  ? "Guardando..."
                  : formulario.id
                    ? "Guardar cambios"
                    : "Crear usuario"}
              </button>
            </div>
          </section>
        </div>
      )}

      {modalConfirmacion && (
        <div className="usuarios-delete-overlay">
          <section className="usuarios-delete-modal">
            <div
              className={`usuarios-delete-icon ${
                modalConfirmacion.tipo === "desactivar" ? "warning" : ""
              }`}
            >
              !
            </div>

            <div className="usuarios-delete-content">
              <span className="usuarios-kicker">
                {modalConfirmacion.tipo === "eliminar"
                  ? "Eliminar usuario"
                  : "Desactivar usuario"}
              </span>

              <h2>{tituloModalConfirmacion}</h2>

              <p>
                Usuario seleccionado:{" "}
                <strong>{modalConfirmacion.usuario.nombre}</strong>
              </p>

              <div
                className={`usuarios-delete-warning ${
                  modalConfirmacion.tipo === "desactivar" ? "warning" : ""
                }`}
              >
                {modalConfirmacion.tipo === "eliminar"
                  ? "Solo se podrá eliminar si no tiene historial registrado. Si ya tiene ventas, caja, compras o movimientos, el sistema no lo eliminará y deberás desactivarlo para conservar la auditoría."
                  : modalConfirmacion.tipo === "activar"
                    ? "El usuario volverá a tener acceso al sistema según el rol y permisos asignados."
                    : "El usuario no podrá iniciar sesión, pero su historial se conservará para auditoría. Podrás volver a activarlo desde esta misma pantalla."}
              </div>
            </div>

            <div className="usuarios-delete-actions">
              <button
                type="button"
                className="cancelar"
                onClick={cerrarModalConfirmacion}
                disabled={procesandoConfirmacion}
              >
                Cancelar
              </button>

              <button
                type="button"
                className={
                  modalConfirmacion.tipo === "eliminar"
                    ? "confirmar"
                    : modalConfirmacion.tipo === "activar"
                      ? "confirmar activar"
                      : "confirmar warning"
                }
                onClick={confirmarAccionUsuario}
                disabled={procesandoConfirmacion}
              >
                {textoBotonConfirmacion}
              </button>
            </div>
          </section>
        </div>
      )}
      {usuarioDetalle && (
        <div className="usuarios-detail-overlay">
          <section className="usuarios-detail-modal">
            <div className="usuarios-modal-header">
              <div>
                <span className="usuarios-kicker">Datos del usuario</span>
                <h2>{usuarioDetalle.nombre}</h2>
                <p>@{usuarioDetalle.usuario}</p>
              </div>

              <button
                type="button"
                className="usuarios-modal-close"
                onClick={cerrarModalVerDatos}
                aria-label="Cerrar ventana"
                title="Cerrar"
              >
                ×
              </button>
            </div>

            <div className="usuarios-detail-grid">
              <div className="usuario-data-row">
                <span>Rol</span>
                <strong>{usuarioDetalle.rol}</strong>
              </div>

              <div className="usuario-data-row">
                <span>Estado</span>
                <strong>
                  {usuarioDetalle.estado === "activo" ? "Activo" : "Inactivo"}
                </strong>
              </div>

              <div className="usuario-data-row">
                <span>Correo</span>
                <strong>{valorVacio(usuarioDetalle.correo)}</strong>
              </div>

              <div className="usuario-data-row">
                <span>Teléfono</span>
                <strong>{valorVacio(usuarioDetalle.telefono)}</strong>
              </div>

              <div className="usuario-data-row">
                <span>Documento / CI</span>
                <strong>{valorVacio(usuarioDetalle.documento)}</strong>
              </div>

              <div className="usuario-data-row">
                <span>Cargo</span>
                <strong>{valorVacio(usuarioDetalle.cargo)}</strong>
              </div>

              <div className="usuario-data-row">
                <span>Expira</span>
                <strong>
                  {valorVacio(usuarioDetalle.fecha_expiracion, "Sin fecha")}
                </strong>
              </div>

              <div className="usuario-data-row">
                <span>Último acceso</span>
                <strong>
                  {valorVacio(usuarioDetalle.ultimo_acceso, "Sin acceso")}
                </strong>
              </div>

              <div className="usuario-data-row full">
                <span>Observaciones</span>
                <strong>{valorVacio(usuarioDetalle.observaciones)}</strong>
              </div>
            </div>

            <div className="usuarios-form-actions">
              <button
                type="button"
                className="usuarios-btn-light"
                onClick={cerrarModalVerDatos}
              >
                Cerrar
              </button>

              <button
                type="button"
                className="usuarios-btn-primary"
                onClick={() => {
                  cerrarModalVerDatos();
                  editarUsuario(usuarioDetalle);
                }}
              >
                Editar usuario
              </button>
            </div>
          </section>
        </div>
      )}
    </section>
  );
}

export default Usuarios;
