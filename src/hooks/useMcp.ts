import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { confirm, open } from "@tauri-apps/plugin-dialog";
import type { Agent, McpConfiguration } from "../types";
import { isLeftoverConfig } from "../utils/agents";
import { changedArgs, parseArgs } from "../utils/mcp";

/** The MCP configuration files and the server being edited. */
export function useMcp(agents: Agent[], setError: (message: string) => void) {
  const [mcpConfigurations, setMcpConfigurations] = useState<McpConfiguration[]>([]);
  const [chosenMcpPath, setSelectedMcpPath] = useState("");
  const [showLeftoverMcp, setShowLeftoverMcp] = useState(false);
  const [mcpName, setMcpName] = useState("");
  const [mcpCommand, setMcpCommand] = useState("");
  const [mcpArgs, setMcpArgs] = useState("");
  const [savedMcpArgs, setSavedMcpArgs] = useState("");
  const [editingMcpName, setEditingMcpName] = useState("");
  const [mcpVariables, setMcpVariables] = useState<Record<string, string>>({});
  const [mcpSecrets, setMcpSecrets] = useState<Record<string, string>>({});

  const leftoverMcp = mcpConfigurations.filter((config) => isLeftoverConfig(config, agents));
  const visibleMcp = showLeftoverMcp ? mcpConfigurations : mcpConfigurations.filter((config) => !leftoverMcp.includes(config));
  const selectedMcpPath = visibleMcp.some((config) => config.path === chosenMcpPath) ? chosenMcpPath : visibleMcp[0]?.path ?? "";

  async function registerMcpConfig() {
    const selected = await open({
      directory: false,
      multiple: false,
      title: "Select an existing MCP configuration",
      filters: [{ name: "MCP configuration", extensions: ["json", "toml"] }],
    });
    if (typeof selected !== "string") return;
    setError("");
    try {
      const configs = await invoke<McpConfiguration[]>("register_mcp_configuration", { path: selected, label: "" });
      setMcpConfigurations(configs);
      setSelectedMcpPath(selected);
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function addMcpServer() {
    if (!selectedMcpPath || !mcpName.trim() || !mcpCommand.trim()) return;
    const args = parseArgs(mcpArgs);
    setError("");
    try {
      const configs = await invoke<McpConfiguration[]>("add_mcp_server", {
        path: selectedMcpPath,
        name: mcpName.trim(),
        command: mcpCommand.trim(),
        args,
      });
      setMcpConfigurations(configs);
      setMcpName("");
      setMcpCommand("");
      setMcpArgs("");
    } catch (reason) {
      setError(String(reason));
    }
  }

  function mcpSecretKey(serverName: string) {
    return JSON.stringify([selectedMcpPath, serverName]);
  }

  function editMcpServer(name: string, command: string, args: string[]) {
    const text = args.join("\n");
    setEditingMcpName(name);
    setMcpCommand(command);
    setMcpArgs(text);
    setSavedMcpArgs(text);
  }

  function stopEditingMcpServer() {
    setEditingMcpName("");
    setMcpCommand("");
    setMcpArgs("");
  }

  async function updateMcpServer() {
    if (!selectedMcpPath || !editingMcpName || !mcpCommand.trim()) return;
    const args = changedArgs(mcpArgs, savedMcpArgs);
    setError("");
    try {
      const configs = await invoke<McpConfiguration[]>("update_mcp_server", {
        path: selectedMcpPath,
        name: editingMcpName,
        command: mcpCommand.trim(),
        args,
      });
      setMcpConfigurations(configs);
      stopEditingMcpServer();
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function removeMcpServer(name: string) {
    if (!selectedMcpPath || !await confirm(`Remove MCP server "${name}" from this configuration? Its saved credential is deleted too.`)) return;
    setError("");
    try {
      setMcpConfigurations(await invoke<McpConfiguration[]>("remove_mcp_server", { path: selectedMcpPath, name }));
    } catch (reason) {
      setError(String(reason));
      // The server can be gone even when deleting its saved credential failed.
      invoke<McpConfiguration[]>("get_mcp_configurations").then(setMcpConfigurations).catch(() => {});
    }
  }

  /** The variable being typed, or else the one that already passes the credential. */
  function mcpVariable(name: string) {
    const saved = mcpConfigurations.find((config) => config.path === selectedMcpPath)
      ?.serverDetails.find((server) => server.name === name)?.credentialVariable;
    return mcpVariables[mcpSecretKey(name)] ?? saved ?? "";
  }

  async function storeMcpCredential(name: string) {
    const key = mcpSecretKey(name);
    const secret = mcpSecrets[key];
    const variable = mcpVariable(name).trim();
    if (!selectedMcpPath || !secret || !variable) return;
    setError("");
    try {
      setMcpConfigurations(await invoke<McpConfiguration[]>("set_mcp_credential", {
        path: selectedMcpPath,
        serverName: name,
        variable,
        secret,
      }));
      setMcpSecrets((current) => ({ ...current, [key]: "" }));
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function removeMcpCredential(name: string) {
    if (!selectedMcpPath) return;
    setError("");
    try {
      setMcpConfigurations(await invoke<McpConfiguration[]>("delete_mcp_credential", {
        path: selectedMcpPath,
        serverName: name,
      }));
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function forgetMcpConfig(config: McpConfiguration) {
    if (!config.custom || !await confirm(`Stop showing "${config.label}" in UASM? The configuration file will not be deleted.`)) return;
    setError("");
    try {
      const configs = await invoke<McpConfiguration[]>("forget_mcp_configuration", { path: config.path });
      setMcpConfigurations(configs);
      setSelectedMcpPath(configs[0]?.path ?? "");
    } catch (reason) {
      setError(String(reason));
    }
  }

  return {
    mcpConfigurations,
    setMcpConfigurations,
    setSelectedMcpPath,
    showLeftoverMcp,
    setShowLeftoverMcp,
    mcpName,
    setMcpName,
    mcpCommand,
    setMcpCommand,
    mcpArgs,
    setMcpArgs,
    editingMcpName,
    setMcpVariables,
    mcpSecrets,
    setMcpSecrets,
    leftoverMcp,
    visibleMcp,
    selectedMcpPath,
    registerMcpConfig,
    addMcpServer,
    mcpSecretKey,
    editMcpServer,
    stopEditingMcpServer,
    updateMcpServer,
    removeMcpServer,
    mcpVariable,
    storeMcpCredential,
    removeMcpCredential,
    forgetMcpConfig,
  };
}
