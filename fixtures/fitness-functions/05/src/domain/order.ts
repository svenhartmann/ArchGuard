import { DbClient } from "../adapters/db";

export function placeOrder(client: DbClient) {
  return client.save("order");
}
