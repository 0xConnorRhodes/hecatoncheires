import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { notify } from "@/stores/noticeStore";
import { Input } from "../ui/Input";
import { Button } from "../ui/Button";
import { SettingContainer } from "../ui/SettingContainer";
import { ShortcutInput } from "./ShortcutInput";

/**
 * The Agent Command section: the agent command shortcut, plus the
 * endpoint URL and auth token it sends to. The endpoint values live
 * in the private declared config (config-private.toml), not in the
 * app settings store; the token field is masked.
 */
export const AgentCommandSettings: React.FC = () => {
  const { t } = useTranslation();
  const [endpointUrl, setEndpointUrl] = useState("");
  const [authToken, setAuthToken] = useState("");
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    const load = async () => {
      try {
        const result = await commands.getAgentCommandConfig();
        if (result.status === "ok") {
          setEndpointUrl(result.data.endpoint_url);
          setAuthToken(result.data.auth_token);
        }
      } finally {
        setLoading(false);
      }
    };
    load();
  }, []);

  const handleSave = async () => {
    setSaving(true);
    try {
      const result = await commands.setAgentCommandConfig({
        endpoint_url: endpointUrl.trim(),
        auth_token: authToken,
      });
      if (result.status === "error") {
        notify({ title: String(result.error) });
      }
    } finally {
      setSaving(false);
    }
  };

  return (
    <>
      <ShortcutInput shortcutId="agent_command" grouped={true} />
      <SettingContainer
        title={t("settings.agentCommand.endpoint.title")}
        description={t("settings.agentCommand.endpoint.description")}
        descriptionMode="tooltip"
        grouped={true}
      >
        <Input
          type="text"
          className="max-w-80"
          value={endpointUrl}
          onChange={(e) => setEndpointUrl(e.target.value)}
          placeholder={t("settings.agentCommand.endpoint.placeholder")}
          variant="compact"
          disabled={loading || saving}
        />
      </SettingContainer>
      <SettingContainer
        title={t("settings.agentCommand.token.title")}
        description={t("settings.agentCommand.token.description")}
        descriptionMode="tooltip"
        grouped={true}
      >
        <div className="flex items-center gap-2">
          <Input
            type="password"
            className="max-w-80"
            value={authToken}
            onChange={(e) => setAuthToken(e.target.value)}
            placeholder={t("settings.agentCommand.token.placeholder")}
            variant="compact"
            disabled={loading || saving}
            autoComplete="off"
          />
          <Button
            onClick={handleSave}
            disabled={loading || saving}
            variant="primary"
            size="md"
          >
            {t("settings.agentCommand.save")}
          </Button>
        </div>
      </SettingContainer>
    </>
  );
};
