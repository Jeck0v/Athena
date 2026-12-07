FROM node:18-alpine

# Common ARG names that people often mistype
ARG NODE_VERSION=18
ARG NODE_ENV=production
ARG API_PORT=3000
ARG DATABASE_URL
ARG BUILD_VERSION=1.0.0
ARG APP_NAME="MyApp"

WORKDIR /app
CMD ["npm", "start"]
