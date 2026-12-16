import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { useSettings } from "../../hooks/useSettings";
import { isComposingKeyEvent } from "../../lib/utils/keyboard";
import { Input } from "../ui/Input";
import { Button } from "../ui/Button";
import { SettingContainer } from "../ui/SettingContainer";

interface MicrophonePriorityProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

/**
 * Editor for the declared microphone priority list (config.toml
 * [microphones] priority). Patterns are tried in order at the start
 * of every recording; the first pattern contained in a present
 * device's name wins. The single-microphone selector above stays a
 * manual override: the list applies while it is set to Default.
 */
export const MicrophonePriority: React.FC<MicrophonePriorityProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    const [newPattern, setNewPattern] = useState("");
    const priority = getSetting("microphone_priority") || [];
    const trimmed = newPattern.trim();
    const updating = isUpdating("microphone_priority");

    const handleAdd = () => {
      if (trimmed && !priority.includes(trimmed)) {
        updateSetting("microphone_priority", [...priority, trimmed]);
        setNewPattern("");
      }
    };

    const handleRemove = (pattern: string) => {
      updateSetting(
        "microphone_priority",
        priority.filter((p) => p !== pattern),
      );
    };

    const handleMove = (index: number, delta: number) => {
      const target = index + delta;
      if (target < 0 || target >= priority.length) return;
      const next = [...priority];
      [next[index], next[target]] = [next[target], next[index]];
      updateSetting("microphone_priority", next);
    };

    const handleKeyPress = (e: React.KeyboardEvent) => {
      if (isComposingKeyEvent(e.nativeEvent)) return;
      if (e.key === "Enter") {
        e.preventDefault();
        handleAdd();
      }
    };

    return (
      <>
        <SettingContainer
          title={t("settings.sound.microphonePriority.title")}
          description={t("settings.sound.microphonePriority.description")}
          descriptionMode={descriptionMode}
          grouped={grouped}
        >
          <div className="flex items-center gap-2">
            <Input
              type="text"
              className="max-w-40"
              value={newPattern}
              onChange={(e) => setNewPattern(e.target.value)}
              onKeyDown={handleKeyPress}
              placeholder={t("settings.sound.microphonePriority.placeholder")}
              variant="compact"
              disabled={updating}
            />
            <Button
              onClick={handleAdd}
              disabled={!trimmed || priority.includes(trimmed) || updating}
              variant="primary"
              size="md"
            >
              {t("settings.sound.microphonePriority.add")}
            </Button>
          </div>
        </SettingContainer>
        {priority.length > 0 && (
          <div
            className={`px-4 p-2 ${grouped ? "" : "rounded-lg border border-line"} flex flex-col gap-1`}
          >
            {priority.map((pattern, index) => (
              <div key={pattern} className="flex items-center gap-1">
                <span className="text-sm flex-1 truncate">{pattern}</span>
                <Button
                  onClick={() => handleMove(index, -1)}
                  disabled={updating || index === 0}
                  variant="secondary"
                  size="sm"
                  aria-label={t("settings.sound.microphonePriority.moveUp", {
                    pattern,
                  })}
                >
                  ↑
                </Button>
                <Button
                  onClick={() => handleMove(index, 1)}
                  disabled={updating || index === priority.length - 1}
                  variant="secondary"
                  size="sm"
                  aria-label={t("settings.sound.microphonePriority.moveDown", {
                    pattern,
                  })}
                >
                  ↓
                </Button>
                <Button
                  onClick={() => handleRemove(pattern)}
                  disabled={updating}
                  variant="secondary"
                  size="sm"
                  aria-label={t("settings.sound.microphonePriority.remove", {
                    pattern,
                  })}
                >
                  ×
                </Button>
              </div>
            ))}
          </div>
        )}
      </>
    );
  },
);
