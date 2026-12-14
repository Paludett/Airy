use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

pub(super) fn listar() -> Result<Vec<String>, String> {
    let mut sistema = System::new();
    sistema.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().without_tasks(),
    );
    if sistema.processes().is_empty() {
        return Err("lista de processos indisponível".into());
    }
    Ok(sistema
        .processes()
        .values()
        .map(|p| p.name().to_string_lossy().into_owned())
        .collect())
}
