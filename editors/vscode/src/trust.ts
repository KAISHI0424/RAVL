// Restricted Mode (T519): which `ravl.serverPath` value may be used (and,
// T1633, which `ravl.cliPath` value: the same rule).
//
// The extension declares `untrustedWorkspaces: { supported: "limited" }`, so
// it runs in folders the user has not trusted. Everything it does there only
// reads files, except starting the server: a folder's own settings could
// point `ravl.serverPath` at a program inside that folder. So in an untrusted
// folder only the user's own setting counts (VS Code also enforces this
// through `restrictedConfigurations`); workspace and folder values are ignored.

/** The parts of `WorkspaceConfiguration.inspect` this needs. */
export interface SettingValues {
  readonly globalValue?: string;
  readonly workspaceValue?: string;
  readonly workspaceFolderValue?: string;
}

/** The `ravl.serverPath` to use, or `""` for "find the server yourself". */
export function serverPathSetting(values: SettingValues | undefined, trusted: boolean): string {
  if (values === undefined) {
    return "";
  }
  const pick = trusted
    ? (values.workspaceFolderValue ?? values.workspaceValue ?? values.globalValue)
    : values.globalValue;
  return (pick ?? "").trim();
}

/**
 * T1633: the server's environment for a `ravl.cliPath` value (already
 * picked by {@link serverPathSetting}): `base` with `RAVL_CLI` set to it, or
 * `undefined` (the server inherits the extension host's environment) when
 * it is empty.
 */
export function serverEnv(
  cliPath: string,
  base: Readonly<Record<string, string | undefined>>,
): Record<string, string | undefined> | undefined {
  return cliPath === "" ? undefined : { ...base, RAVL_CLI: cliPath };
}
