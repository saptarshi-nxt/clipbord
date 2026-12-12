import type {AiProvider} from './api';

export const AI_PROVIDERS: {id: AiProvider; name: string; baseUrl: string; model: string; note: string}[] = [
  {id: 'openai', name: 'OpenAI', baseUrl: 'https://api.openai.com/v1', model: 'gpt-4o-mini', note: 'Use an OpenAI API key and a chat-capable model. API usage is billed separately from ChatGPT subscriptions.'},
  {id: 'anthropic', name: 'Anthropic', baseUrl: 'https://api.anthropic.com/v1', model: '', note: 'Uses the native Claude Messages API. Fetch available models with an Anthropic API key, or enter a model ID.'},
  {id: 'openrouter', name: 'OpenRouter', baseUrl: 'https://openrouter.ai/api/v1', model: '', note: 'Fetch the live model catalog and enable “Show free models only” to see models reporting zero input/output token prices. Quotas and other charges may still apply.'},
  {id: 'sarvam', name: 'Sarvam', baseUrl: 'https://api.sarvam.ai/v2', model: '', note: 'Uses the Sarvam V2 chat API and subscription key. Fetch the current catalog; image input depends on the selected model.'},
  {id: 'bedrock', name: 'AWS Bedrock', baseUrl: 'https://bedrock-mantle.us-east-1.api.aws/v1', model: '', note: 'Use a Bedrock API key (bearer token), not an AWS access-key/secret pair. Set your region in the endpoint. Mantle supports model discovery; Runtime endpoints require manual model IDs. Some models require /openai/v1 instead of /v1.'},
  {id: 'azure', name: 'Microsoft Azure Foundry', baseUrl: '', model: '', note: 'Enter your resource’s v1 endpoint, such as https://YOUR-RESOURCE.openai.azure.com/openai/v1, and its API key. Use your model deployment name where required; catalog entries may not be deployed.'},
  {id: 'custom', name: 'Custom / local provider', baseUrl: 'http://localhost:1234/v1', model: '', note: 'Use an OpenAI-compatible server. Local loopback servers may omit the API key. Fetch models if the server exposes /models, or add a custom model ID.'},
];
