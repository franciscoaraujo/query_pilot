import type { QueryModel, QueryValidationResult } from "@/types/query";

export type AiProviderKind = "ollama" | "openAi" | "gemini" | "anthropic";

export interface AiProviderConfig {
  id: string;
  name: string;
  kind: AiProviderKind;
  endpoint: string;
  model: string;
  isActive: boolean;
  hasApiKey: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface SaveAiProviderInput {
  id?: string;
  name: string;
  kind: AiProviderKind;
  endpoint?: string;
  model: string;
  apiKey?: string;
  isActive: boolean;
}

export interface AiTestResult {
  success: boolean;
  latencyMs: number;
  message: string;
  availableModels: string[];
}

export interface TableRefInput {
  schema: string;
  table: string;
}

export interface AiQueryProposal {
  explanation: string;
  model: QueryModel;
  sql: string;
  validation: QueryValidationResult;
}

export interface AiDebugProposal {
  diagnosis: string;
  model: QueryModel | null;
  suggestedSql: string | null;
  validation: QueryValidationResult | null;
}

export interface JoinSuggestion {
  sourceSchema: string;
  sourceTable: string;
  sourceColumn: string;
  targetSchema: string;
  targetTable: string;
  targetColumn: string;
  reason: string;
}

export type AiCanvasAction =
  | { type: "addTable"; schema: string; table: string }
  | {
      type: "connectTables";
      sourceSchema: string;
      sourceTable: string;
      sourceColumn: string;
      targetSchema: string;
      targetTable: string;
      targetColumn: string;
    }
  | { type: "removeTable"; schema: string; table: string };

export interface AiCanvasProposal {
  explanation: string;
  actions: AiCanvasAction[];
}

export interface PerformanceAdvice {
  explainPlan: string;
  summary: string;
  recommendations: string[];
}
